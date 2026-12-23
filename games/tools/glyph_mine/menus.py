"""Everything on the screen: the menus, and what is shown while playing.

All of it is text. Frames and buttons are drawn by ascii.lua, which knows
whether the mouse is over them.

The shorter side of the screen is 720 units. What depends on its shape is
placed by interface.lua.
"""

import re

from art import Picture, look, read
from ron import GAME, File, linear, number, text, vector

BONE, GRAY = "#efe6d2", "#a39a88"
AMBER, RED, GREEN = "#ffb43c", "#ff4a55", "#5dffb0"
BLACK, LINE = "#040305", "#7a6448"
FONT = 'font: Some("monospace")'
#: Everything stands on a grid. The size of its letters and the place of one,
#: as in ascii.lua.
SIZE, WIDE, HIGH = 20, 12.05, 25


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


def panel(alpha=0.94):
    """The dark behind letters, so that they can be read. It has no edge."""
    return f"(color: {linear(BLACK, alpha)}, corner: 0)"


def cells(x, y, wide=None, high=1):
    """A place on the grid of a window, counted from 0. Without a width, it is
    as large as its text."""
    size = (wide * WIDE, high * HIGH) if wide else None
    return dict(anchor="TopLeft", position=(x * WIDE, y * HIGH), size=size)


NOTHING = "(0, 0, 0, 0)"
BUTTON = f"(hover_color: {NOTHING}, pressed_color: {NOTHING}, focus_color: {NOTHING})"
QUIET = f"(keyboard: false, {BUTTON[1:]}"


class Menus(File):
    def button(self, name, parent, label, x, y, wide, high=3, **more):
        return self.add(
            name, parent, UiElement=element(**cells(x, y, wide, high), **more), UiPanel=panel(), UiText=words(label, SIZE),
            UiButton=BUTTON,
        )

    def window(self, name, parent, wide, high, lines=()):
        """A menu in the middle, with a frame of letters. `lines` are the rows
        with a line from side to side."""
        rows = [
            "+" + "-" * (wide - 2) + "+" if y in (0, high - 1, *lines) else "|" + " " * (wide - 2) + "|"
            for y in range(high)
        ]
        window = self.add(name, parent, UiElement=element(size=(wide * WIDE, high * HIGH), visible=False), UiPanel=panel())
        self.add("Frame", window, UiElement=element(**cells(0, 0)), UiText=words("\n".join(rows), SIZE, LINE, "TopLeft"))
        return window

    def label(self, name, parent, content, x, y, wide, size=SIZE, color=BONE, high=1, visible=True, **more):
        return self.add(name, parent, UiElement=element(**cells(x, y, wide, high), visible=visible), UiText=words(content, size, color, **more))

    def title(self, name, parent, content, y, wide, color=AMBER):
        """A large word. ascii.lua makes it of small letters."""
        return self.label(name, parent, content, 0, y, wide, 9, color, high=3)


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
    menus.add("Title wide", home, UiElement=element("Top", (0, 52)), UiPanel=panel(0.75), UiText=letters([whole], 15.5))
    menus.add("Title high", home, UiElement=element("Top", (0, 120), visible=False), UiPanel=panel(0.75), UiText=letters([both], 19.5))


def home(menus, menu):
    screen = menus.add("Home", menu, UiElement=element(fill=(1, 1)))
    titles(menus, screen)
    menus.add("Tagline", screen, UiElement=element("Top", (0, 262), padding=(WIDE, 0)), UiPanel=panel(0.88),
              UiText=words("A dark mine, and a word that opens the door.", SIZE, BONE))
    choices = menus.add("Choices", screen, UiElement=element("Bottom", (0, -44), (38 * WIDE, 9 * HIGH)))
    menus.button("Play", choices, "Play", 0, 0, 38)
    menus.button("Choose level", choices, "Levels", 0, 3, 19)
    menus.button("Options", choices, "Settings", 19, 3, 19)
    menus.button("Quit", choices, "Quit", 0, 6, 38)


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
    menus.add("Levels title", screen, UiElement=element("Top", (0, 34)), UiText=words("LEVELS", 14, AMBER))
    cards = menus.add("Cards", screen, UiElement=element(position=(0, 34), size=(97 * WIDE, 17 * HIGH)))
    for number_, level in enumerate(levels(), 1):
        # Moved by the script on high screens.
        card = menus.button(f"Level {number_}", cards, "", (number_ - 1) * 33, 0, 31, 17)
        menus.add("Map", card, UiElement=element(**cells(1, 1)), UiText=letters([small_map(level["scene"])], 12.8, "TopLeft"))
        menus.add("Lock", card, UiElement=element(**cells(1, 1, 29, 9), visible=False), UiPanel=panel(0.72), UiText=words(LOCK, 16, GRAY))
        menus.label("Name", card, f"{number_}  {level['name']}", 2, 11, None)
        menus.label("Word", card, "_ _ _", 2, 13, None, align="TopLeft")
        menus.label("Best", card, "No time yet", 2, 15, None, color=GRAY)


LOCK = r"""   .---.   
  /     \  
  |     |  
###########
####   ####
##### #####
###########"""
CHOICES = ("Auto", "Low", "Medium", "High")


def settings(menus, menu):
    screen = menus.window("Settings", menu, 52, 17, [5])
    menus.title("Settings title", screen, "SETTINGS", 1.5, 52)
    for name, y in (("Sounds", 6), ("Music", 9)):
        menus.label(f"{name} label", screen, name, 3, y, 8, high=3, align="Left")
        bar = menus.add(
            name, screen, UiElement=element(**cells(11, y, 32, 3), padding=(1.5 * WIDE, 0)),
            UiBar=f"(value: 1, color: {NOTHING}, slider: true, knob_color: {NOTHING}, focus_color: {NOTHING})",
        )
        menus.add(f"{name} bar", bar, UiElement=element(), UiText=words("[" + "=" * 30 + "]", SIZE, AMBER))
        menus.label(f"{name} value", screen, "100%", 44, y, 5, high=3, align="Right")
    menus.label("Quality label", screen, "Picture quality", 3, 12, 46, align="Left")
    for index, name in enumerate(CHOICES):
        menus.button(name, screen, name, 2 + index * 12, 13, 12)


def paused(menus, menu):
    screen = menus.window("Paused", menu, 38, 23, [6])
    menus.title("Paused title", screen, "PAUSED", 1.5, 38)
    menus.label("Paused level", screen, "1  First shaft", 0, 5, 38, color=GRAY)
    buttons = [("Go on", "Go on"), ("Start again", "Start again"), ("Other level", "Levels"), ("Pause settings", "Settings"),
               ("Main menu", "Main menu")]
    for index, (name, label) in enumerate(buttons):
        menus.button(name, screen, label, 2, 7 + index * 3, 34)


def over(menus, menu):
    """What comes after a level: lost or won."""
    screen = menus.window("Lost", menu, 42, 20, [9])
    menus.title("Lost title", screen, "LOST", 1.5, 42, RED)
    menus.label("Lost says", screen, "The dark got you.", 0, 5, 42)
    menus.label("Lost word", screen, "_ _ _", 0, 6.5, 42, 26, GRAY)
    menus.label("Lost help", screen, "", 0, 8, 42, color=GRAY)
    for index, (name, label) in enumerate([("Try again", "Try again"), ("Lost levels", "Levels"), ("Lost home", "Main menu")]):
        menus.button(name, screen, label, 2, 10 + index * 3, 38)

    screen = menus.window("Done", menu, 42, 23, [8])
    menus.title("Done title", screen, "OPEN!", 1.5, 42, GREEN)
    menus.label("Done says", screen, "The word opened the door.", 0, 5, 42)
    menus.label("Done word", screen, "_ _ _", 0, 6.5, 42, 26, GRAY)
    for name, title, x in (("Done time", "Your time", 2), ("Done best", "Best time", 21)):
        menus.label(f"{name} title", screen, title, x, 9, 19, color=GRAY)
        menus.label(name, screen, "0:00", x, 10, 19)
    menus.label("Done help", screen, "", 0, 11.5, 42, color=GRAY)
    menus.button("Next", screen, "Next level", 2, 13, 38)
    menus.button("Again", screen, "Again", 2, 16, 19)
    menus.button("Done levels", screen, "Levels", 21, 16, 19)
    menus.button("Done home", screen, "Main menu", 2, 19, 38)
    # After the last level, all of them are shown instead.
    menus.label("All times", screen, "1  First shaft   0:00", 2, 12, 38, high=3, color=GRAY, visible=False)


def playing(menus, root):
    status = menus.add("Status", root, UiElement=element(fill=(1, 1), visible=False))
    dark = panel(0.88)
    menus.add("Hearts", status, UiElement=element("TopLeft", (20, 16), padding=(8, 4)), UiPanel=dark, UiText=words("<3 <3 <3", 12, RED))
    menus.add("Spelled", status, UiElement=element("Top", (0, 18)), UiPanel=dark, UiText=words("[ _ _ _ ]", 28))
    menus.add("Time", status, UiElement=element("TopRight", (-130, 22)), UiPanel=dark, UiText=words("[ 0:00 ]", 22))
    menus.add("Pause", root, UiElement=element("TopRight", (-20, 12), (100, 48), visible=False), UiPanel=dark,
              UiText=words("[ || ]", 22), UiButton=QUIET)
    menus.add("Banner", root, UiElement=element("Bottom", (0, -40), visible=False), UiPanel=dark, UiText=words("1  First shaft", SIZE, AMBER))
    menus.add("Hurt", root, UiElement=element(visible=False, order=-1), UiText=words("#", SIZE, RED))

    stick = menus.add("Stick", root, UiElement=element("BottomLeft", (36, -120), (216, 216), visible=False), UiText=words(ring(), 14, BONE),
                      UiPanel=f"(color: {linear(BLACK, 0.7)}, corner: 108)",
                      UiButton=QUIET)
    menus.add("Knob", stick, UiElement=element(), UiText=words(KNOB, 16, AMBER))


KNOB = """  @@@@@  
 @@ ^ @@ 
@@ < > @@
 @@ v @@ 
  @@@@@  """


def ring(wide=25, high=12):
    """A circle of letters, which are twice as high as wide."""
    def sign(x, y):
        far = (((x + 0.5) / wide * 2 - 1) ** 2 + ((y + 0.5) / high * 2 - 1) ** 2) ** 0.5
        return "o" if 0.86 < far <= 1.03 else "." if far <= 0.86 and (x + y) % 2 == 0 else " "

    return "\n".join("".join(sign(x, y) for x in range(wide)) for y in range(high))


def build():
    menus = Menus()
    root = menus.add("Interface", UiElement=element(fill=(1, 1), order=1), Scripts='[(file: "scripts/interface.lua")]')
    playing(menus, root)
    menu = menus.add("Menu", root, UiElement=element(fill=(1, 1), visible=False), UiPanel=panel(0.5))
    for part in (home, choice, settings, paused, over):
        part(menus, menu)
    back = dict(anchor="TopLeft", position=(24, 20), size=(12 * WIDE, 3 * HIGH), visible=False)
    menus.add("Back", menu, UiElement=element(**back), UiPanel=panel(), UiText=words("Back", SIZE), UiButton=BUTTON)
    menus.add("Keys", menu, UiElement=element("BottomRight", (-24, -20), visible=False),
              UiText=words("[W][A][S][D] or arrows", 18, GRAY))
    # The dark that falls over the screen, and its torn edge.
    fade = menus.add("Fade", root, UiElement=element("Top", fill=(1, 0), size=(0, HIGH), visible=False, order=5), UiPanel=panel(1))
    menus.add("Fade edge", fade, UiElement=element("Bottom", (0, 4 * HIGH)), UiText=words("#", SIZE, GRAY))
    menus.save("prefabs/interface.prefab.ron")
