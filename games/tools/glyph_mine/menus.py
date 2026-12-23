"""Everything on the screen: the menus, and what is shown while playing.

The shorter side of the screen is 720 units. What depends on its shape is
placed by interface.lua.
"""

import re

from art import Picture, look, read
from ron import GAME, File, linear, number, text, vector

BONE, GRAY, DIM = "#efe6d2", "#a39a88", "#6d6658"
AMBER, RED, GREEN = "#ffb43c", "#ff4a55", "#5dffb0"
INK, LINE = "#0b0a0c", "#4a3f30"
FONT = 'font: Some("monospace")'


def levels():
    """The names and words, from the script that knows them."""
    found = (GAME / "scripts" / "game.lua").read_text(encoding="utf8")
    return [
        dict(re.findall(r'(\w+) = "([^"]*)"', entry))
        for entry in re.findall(r"\t\{\n(\t\tscene.*?)\t\},\n", found, re.S)
    ]


# --------------------------------------------------------------------- pieces

def element(anchor=None, position=None, size=None, fill=None, padding=None, visible=True, order=None):
    parts = []
    if anchor:
        parts.append(f"anchor: {anchor}")
    for name, value in (("position", position), ("size", size), ("fill", fill), ("padding", padding)):
        if value:
            parts.append(f"{name}: {vector(*value)}")
    if not visible:
        parts.append("visible: false")
    if order:
        parts.append(f"order: {order}")
    return f"({', '.join(parts)})"


def words(content, size=22, color=BONE, align=None):
    align = f", align: {align}" if align else ""
    return f"(text: {text(content)}, size: {number(size)}, {FONT}, color: {linear(color)}{align})"


def letters(pictures, size, align="Center"):
    """A picture made of letters, on the screen."""
    content, colors, palette = look(pictures)
    palette = ", ".join(linear(color) for color in palette)
    return f"(text: {text(content)}, colors: {text(colors)}, palette: [{palette}], size: {number(size)}, {FONT}, align: {align})"


def icon(name, size=24, color=BONE, gap=14, filled=True):
    filled = ", filled: true" if filled else ""
    return f"(name: {text(name)}{filled}, size: {number(size)}, gap: {number(gap)}, color: {linear(color)})"


def panel(color=INK, alpha=0.94, border=0, edge=LINE, edge_alpha=1.0):
    return f"(color: {linear(color, alpha)}, corner: 0, border: {number(border)}, border_color: {linear(edge, edge_alpha)})"


def column(gap=14, align="Stretch"):
    return f"(gap: {number(gap)}, align: {align})"


def row(gap=12):
    return f"(direction: Right, gap: {number(gap)})"


BUTTON = f"(hover_color: {linear(AMBER, 0.16)}, pressed_color: (0, 0, 0, 0.4))"
BRIGHT = "(hover_color: (1, 1, 1, 0.28), pressed_color: (0, 0, 0, 0.25))"
HIGH = 58


class Menus(File):
    def button(self, name, parent, label, sign, size=(0, HIGH), main=False, visible=True, letters_high=23):
        color = INK if main else BONE
        return self.add(
            name, parent,
            UiElement=element(size=size, visible=visible),
            UiPanel=panel(AMBER, 1) if main else panel("#17130f", 0.95, border=1.5),
            UiText=words(label, letters_high, color),
            UiIcon=icon(sign, 25, color if main else AMBER),
            UiButton=BRIGHT if main else BUTTON,
        )

    def window(self, name, parent, wide):
        """A menu in the middle, with its parts below each other."""
        return self.add(
            name, parent, UiElement=element(size=(wide, 0), padding=(34, 30), visible=False),
            UiPanel=panel(border=2), UiList=column(),
        )

    def label(self, name, parent, content, size=22, color=BONE, **more):
        return self.add(name, parent, UiElement=element(size=more.pop("box", None), visible=more.pop("visible", True)),
                        UiText=words(content, size, color, **more))

    def line(self, parent):
        self.add("Line", parent, UiElement=element(size=(0, 2)), UiPanel=panel(LINE, 1))


# --------------------------------------------------------------------- screens

def titles(menus, home):
    """The name of the game in one line, and in two for high screens."""
    whole = read("title")[0]
    cut = next(at for at in range(50, 66) if all(line[at : at + 4].strip() == "" for line in whole.letters))
    part = lambda first, last: Picture([line[first:last] for line in whole.letters], [line[first:last] for line in whole.colors])

    def middle(picture, wide):
        used = [at for line in picture.letters for at, letter in enumerate(line) if letter != " "]
        first, last = min(used), max(used) + 1
        left = (wide - (last - first)) // 2
        rows = [(" " * left + line[first:last]).ljust(wide) for line in picture.letters]
        tints = [([None] * left + line[first:last] + [None] * wide)[:wide] for line in picture.colors]
        return Picture(rows, tints)

    glyph, mine = part(0, cut), part(cut, whole.columns)
    wide = max(glyph.columns, mine.columns)
    glyph, mine = middle(glyph, wide), middle(mine, wide)
    gap = Picture([" " * wide], [[None] * wide])
    both = Picture(glyph.letters + gap.letters + mine.letters, glyph.colors + gap.colors + mine.colors)
    menus.add("Title wide", home, UiElement=element("Top", (0, 52)), UiText=letters([whole], 15.5))
    menus.add("Title high", home, UiElement=element("Top", (0, 120), visible=False), UiText=letters([both], 19.5))


def home(menus, menu):
    screen = menus.add("Home", menu, UiElement=element(fill=(1, 1)))
    titles(menus, screen)
    menus.add("Tagline", screen, UiElement=element("Top", (0, 262)),
              UiText=words("A dark mine, and a word that opens the door.", 21, BONE))
    choices = menus.add("Choices", screen, UiElement=element("Bottom", (0, -44), (380, 0), (0, 0)), UiList=column(12))
    menus.button("Play", choices, "Play", "play", (0, 66), main=True, letters_high=27)
    pair = menus.add("Home row", choices, UiElement=element(size=(0, HIGH)), UiList=row())
    menus.button("Choose level", pair, "Levels", "map-trifold", (184, HIGH))
    menus.button("Options", pair, "Settings", "gear-six", (184, HIGH))
    menus.button("Quit", choices, "Quit", "sign-out")


#: What a letter on a map becomes on the small one, and its color.
MARKS = {"T": ("*", AMBER), "b": ("*", "#8a5a2a"), "B": ("*", AMBER), "D": ("D", GREEN), "P": ("@", BONE), "g": ("+", "#6fe0ff"),
         "h": ("+", "#6fe0ff"), "o": ("O", "#b98aff"), "O": ("O", "#b98aff"), "s": ("&", "#9a6bff"), "c": ("m", RED), "C": ("m", RED),
         "^": ("^", GRAY)}
MAP = (45, 14)  # letters


def small_map(name):
    """The map of a level with one letter for two meters, one below the other."""
    lines = (GAME / "levels" / f"{name}.txt").read_text(encoding="utf8").splitlines()
    lines = [line for line in lines if line[0] == "#"]
    used = [y for y, line in enumerate(lines) if set(line) - set("#T")]
    lines = lines[max(min(used) - 2, 0) : max(used) + 2]
    used = [x for line in lines for x, letter in enumerate(line) if letter != "#"]
    lines = [line[max(min(used) - 1, 0) : max(used) + 2] for line in lines]
    rows, tints = [], []
    for y in range(0, len(lines), 2):
        pair = lines[y], lines[y + 1] if y + 1 < len(lines) else "#" * len(lines[0])
        letters_, colors = "", []
        for both in zip(*pair):
            mark = next((MARKS[letter] for letter in both if letter in MARKS), None)
            solid = all(letter in "#T" for letter in both)
            letter, color = mark or (("#", "#5d5140") if solid else (".", "#4a4438"))
            letters_ += letter
            colors.append(color)
        rows.append(letters_)
        tints.append(colors)
    wide, high = MAP
    left, top = (wide - len(rows[0])) // 2, (high - len(rows)) // 2
    assert left >= 0 and top >= 0, f"the small map of {name} is {len(rows[0])} by {len(rows)}"
    empty = " " * wide, [None] * wide
    rows = [empty[0]] * top + [(" " * left + line).ljust(wide) for line in rows]
    tints = [empty[1]] * top + [([None] * left + line + [None] * wide)[:wide] for line in tints]
    rows += [empty[0]] * (high - len(rows))
    tints += [empty[1]] * (high - len(tints))
    return Picture(rows, tints)


def choice(menus, menu):
    screen = menus.add("Levels", menu, UiElement=element(fill=(1, 1), visible=False))
    menus.add("Levels title", screen, UiElement=element("Top", (0, 40)), UiText=words("Levels", 44, AMBER))
    cards = menus.add("Cards", screen, UiElement=element(position=(0, 34)), UiList=row(20))
    for number_, level in enumerate(levels(), 1):
        card = menus.add(f"Level {number_}", cards, UiElement=element(size=(376, 412)), UiPanel=panel("#100d0b", 0.97, border=1.5),
                         UiButton=BUTTON)
        menus.add("Map", card, UiElement=element("TopLeft", (14, 14)), UiText=letters([small_map(level["scene"])], 12.8, "TopLeft"))
        menus.add("Lock", card, UiElement=element("TopLeft", (14, 14), (348, 226), visible=False), UiPanel=panel("#100d0b", 0.72),
                  UiIcon=icon("lock-key", 54, GRAY))
        menus.add("Name", card, UiElement=element("TopLeft", (22, 256)), UiText=words(f"{number_}  {level['name']}", 25))
        menus.add("Word", card, UiElement=element("TopLeft", (22, 304)), UiText=words("_ _ _", 23, GRAY, "TopLeft"))
        menus.add("Best", card, UiElement=element("TopLeft", (22, 356)), UiText=words("No time yet", 20, GRAY),
                  UiIcon=icon("timer", 23, GRAY, 10))


CHOICES = ("Auto", "Low", "Medium", "High")


def settings(menus, menu):
    screen = menus.window("Settings", menu, 620)
    menus.label("Settings title", screen, "Settings", 40, AMBER)
    menus.line(screen)
    for name, sign in (("Sounds", "speaker-high"), ("Music", "music-notes")):
        line = menus.add(f"{name} row", screen, UiElement=element(size=(0, 56)), UiList=row(16))
        menus.add(f"{name} icon", line, UiElement=element(size=(30, 34)), UiIcon=icon(sign, 28, AMBER))
        menus.label(f"{name} label", line, name, 23, align="Left", box=(130, 40))
        menus.add(name, line, UiElement=element(size=(360, 34), padding=(0, 9)), UiPanel=panel("#2a231b", 0),
                  UiBar=f"(value: 1, color: {linear(AMBER)}, slider: true)")
    line = menus.add("Quality label row", screen, UiElement=element(size=(0, 40)), UiList=row(16))
    menus.add("Quality icon", line, UiElement=element(size=(30, 34)), UiIcon=icon("monitor", 28, AMBER))
    menus.label("Quality label", line, "Picture quality", 23, align="Left", box=(506, 40))
    line = menus.add("Quality row", screen, UiElement=element(size=(0, HIGH)), UiList=row(12))
    for name in CHOICES:
        menus.add(name, line, UiElement=element(size=(129, HIGH)), UiPanel=panel("#17130f", 0.95, border=1.5), UiText=words(name, 21),
                  UiButton=BUTTON)


def paused(menus, menu):
    screen = menus.window("Paused", menu, 470)
    menus.label("Paused title", screen, "Paused", 40, AMBER)
    menus.label("Paused level", screen, "1  First shaft", 22, GRAY)
    menus.line(screen)
    menus.button("Go on", screen, "Go on", "play", (0, 66), main=True, letters_high=26)
    menus.button("Start again", screen, "Start again", "arrow-clockwise")
    menus.button("Other level", screen, "Levels", "map-trifold")
    menus.button("Pause settings", screen, "Settings", "gear-six")
    menus.button("Main menu", screen, "Main menu", "house")


def over(menus, menu):
    """What comes after a level: lost or won."""
    screen = menus.window("Lost", menu, 540)
    menus.label("Lost title", screen, "The dark got you", 38, RED)
    menus.label("Lost word", screen, "_ _ _", 34, GRAY)
    menus.label("Lost help", screen, "", 21, GRAY)
    menus.line(screen)
    menus.button("Try again", screen, "Try again", "arrow-clockwise", (0, 66), main=True, letters_high=26)
    menus.button("Lost levels", screen, "Levels", "map-trifold")
    menus.button("Lost home", screen, "Main menu", "house")

    screen = menus.window("Done", menu, 600)
    menus.label("Done title", screen, "The door is open", 38, GREEN)
    menus.label("Done word", screen, "_ _ _", 40, GRAY)
    menus.line(screen)
    line = menus.add("Times", screen, UiElement=element(size=(0, 76)), UiList=row(0))
    for name, title in (("Done time", "Your time"), ("Done best", "Best time")):
        box = menus.add(f"{name} box", line, UiElement=element(size=(266, 76)), UiList=column(4, "Center"))
        menus.label(f"{name} title", box, title, 19, GRAY)
        menus.label(name, box, "0:00", 34)
    menus.label("Done help", screen, "", 21, GRAY)
    # After the last level, all of them are shown instead.
    table = menus.add("All times", screen, UiElement=element(visible=False), UiList=column(6))
    for number_, level in enumerate(levels(), 1):
        line = menus.add(f"All row {number_}", table, UiElement=element(size=(0, 34)), UiList=row(0))
        menus.label(f"All name {number_}", line, f"{number_}  {level['name']}", 22, align="Left", box=(420, 34))
        menus.label(f"All time {number_}", line, "0:00", 22, AMBER, align="Right", box=(112, 34))
    menus.button("Next", screen, "Next level", "arrow-right", (0, 66), main=True, letters_high=26)
    pair = menus.add("Done row", screen, UiElement=element(size=(0, HIGH)), UiList=row(14))
    menus.button("Again", pair, "Again", "arrow-clockwise", (259, HIGH))
    menus.button("Done levels", pair, "Levels", "map-trifold", (259, HIGH))
    menus.button("Done home", screen, "Main menu", "house")


def playing(menus, root):
    status = menus.add("Status", root, UiElement=element(fill=(1, 1), visible=False))
    hearts = menus.add("Hearts", status, UiElement=element("TopLeft", (22, 18), (144, 48), padding=(12, 4)), UiPanel=panel(alpha=0.7), UiList=row(6))
    for index in range(1, 4):
        menus.add(f"Heart {index}", hearts, UiElement=element(size=(36, 40)), UiIcon=icon("heart", 32, RED))
    menus.add("Spelled", status, UiElement=element("Top", (0, 18), (330, 48)), UiPanel=panel(alpha=0.7), UiText=words("_ _ _", 30))
    menus.add("Time", status, UiElement=element("TopRight", (-84, 18), (124, 48)), UiPanel=panel(alpha=0.7),
              UiText=words("0:00", 23), UiIcon=icon("timer", 23, GRAY, 8))
    menus.add("Pause", root, UiElement=element("TopRight", (-22, 18), (52, 48), visible=False), UiPanel=panel(alpha=0.7, border=1.5),
              UiIcon=icon("pause", 25), UiButton=f"(keyboard: false, {BUTTON[1:]}")
    banner = menus.add("Banner", root, UiElement=element("Bottom", (0, -40), padding=(26, 18), visible=False), UiPanel=panel(alpha=0.88, border=1.5),
                       UiList=column(8, "Center"))
    menus.add("Banner level", banner, UiText=words("1  First shaft", 26, AMBER), UiIcon=icon("lamp", 28, AMBER, 12))
    menus.label("Banner hint", banner, "", 20)
    menus.add("Hurt", root, UiElement=element(fill=(1, 1), visible=False), UiPanel=panel(RED, 0.35))

    stick = menus.add("Stick", root, UiElement=element("BottomLeft", (36, -120), (210, 210), visible=False),
                      UiPanel=f"(color: {linear(INK, 0.45)}, corner: 105, border: 2, border_color: {linear(BONE, 0.4)})",
                      UiButton="(keyboard: false, hover_color: (0, 0, 0, 0), pressed_color: (0, 0, 0, 0))")
    menus.add("Knob", stick, UiElement=element(size=(92, 92)), UiPanel=f"(color: {linear(AMBER, 0.85)}, corner: 46)",
              UiIcon=icon("arrows-out-cardinal", 44, INK))


def build():
    menus = Menus()
    root = menus.add("Interface", UiElement=element(fill=(1, 1), order=1), Scripts='[(file: "scripts/interface.lua")]')
    playing(menus, root)
    menu = menus.add("Menu", root, UiElement=element(fill=(1, 1), visible=False), UiPanel=panel("#020203", 0.5))
    for part in (home, choice, settings, paused, over):
        part(menus, menu)
    menus.add("Back", menu, UiElement=element("TopLeft", (24, 24), (140, HIGH), visible=False), UiPanel=panel("#17130f", 0.95, border=1.5),
              UiText=words("Back", 23), UiIcon=icon("arrow-left", 25, AMBER), UiButton=BUTTON)
    menus.add("Keys", menu, UiElement=element("BottomRight", (-24, -20), visible=False),
              UiText=words("WASD or arrows", 19, GRAY), UiIcon=icon("keyboard", 25, GRAY, 10))
    menus.add("Fade", root, UiElement=element(fill=(1, 1), visible=False, order=5), UiPanel=panel("#000000", 1))
    menus.save("prefabs/interface.prefab.ron")
