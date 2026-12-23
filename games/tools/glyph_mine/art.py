"""Reads the pictures made of letters, and changes their colors."""

from ron import GAME, linear, number, text, vector

KEYS = "0123456789abcdefghijklmnopqrstuvwxyz"
#: The height of a letter's place in meters. It is half as wide.
SIZE = 0.25
BLACK = "(0, 0, 0, 1)"


def rgb(color):
    return tuple(int(color[at : at + 2], 16) for at in (1, 3, 5))


def hexed(color):
    return "#%02x%02x%02x" % tuple(max(0, min(255, round(part))) for part in color)


def times(color, tint, strength=1.0):
    """A color seen through another one."""
    return hexed([a * b / 255 * strength for a, b in zip(rgb(color), rgb(tint))])


class Picture:
    """Rows of letters, with a color or None for each letter."""

    def __init__(self, letters, colors):
        self.letters, self.colors = letters, colors

    @property
    def columns(self):
        return len(self.letters[0])

    @property
    def rows(self):
        return len(self.letters)


def read(name):
    """The pictures in art/<name>.txt."""
    palette, pictures = [], []
    for line in (GAME / "art" / f"{name}.txt").read_text(encoding="utf8").splitlines():
        if line.startswith("palette"):
            palette = line.split()[1:]
        elif line.startswith("picture"):
            pictures.append(Picture([], []))
        else:
            half = (len(line) - 3) // 2
            pictures[-1].letters.append(line[1 : 1 + half])
            keys = line[2 + half : 2 + 2 * half]
            pictures[-1].colors.append([None if key == " " else palette[KEYS.index(key)] for key in keys])
    return pictures


def drawn(rows, color):
    """A picture typed by hand, in one color."""
    return Picture(rows, [[None if letter == " " else color for letter in row] for row in rows])


def fewer(colors):
    """Puts colors that are close together until there is a key for each."""
    counts = {}
    for color in colors:
        counts[color] = counts.get(color, 0) + 1
    known = {color: color for color in counts}
    while len(counts) > len(KEYS):
        rare = min(counts, key=counts.get)
        amount = counts.pop(rare)
        far = lambda other: sum((a - b) ** 2 for a, b in zip(rgb(rare), rgb(other)))
        close = min(counts, key=far)
        counts[close] += amount
        known = {color: close if now == rare else now for color, now in known.items()}
    return known


def look(pictures):
    """The text, the key of each letter's color, and the palette."""
    used = [color for picture in pictures for row in picture.colors for color in row if color]
    known = fewer(used)
    palette = sorted(set(known.values()))
    key = {color: KEYS[palette.index(now)] for color, now in known.items()}
    letters = "\n".join(row for picture in pictures for row in picture.letters)
    colors = "\n".join(
        "".join(key[color] if color else " " for color in row) for picture in pictures for row in picture.colors
    )
    return letters, colors, palette


def text_2d(pictures, anchor="Bottom", unlit=False, backing=True, glow=1, picture=0):
    """The component that shows one of some pictures of the same size. `glow`
    makes its colors brighter than the light alone does."""
    letters, colors, palette = look(pictures)
    parts = [f"text: {text(letters)}", f"size: {number(SIZE)}", "column: 0.5", f"anchor: {anchor}"]
    parts += ['font: Some("monospace")', f"colors: {text(colors)}"]
    parts.append(f"palette: [{', '.join(linear(color) for color in palette)}]")
    if glow != 1:
        parts.append(f"color: {vector(glow, glow, glow, 1)}")
    if backing:
        parts.append(f"backing: {BLACK}")
    if len(pictures) > 1:
        parts.append(f"rows: {pictures[0].rows}")
    if picture:
        parts.append(f"picture: {picture}")
    if unlit:
        parts.append("unlit: true")
    return f"({', '.join(parts)})"
