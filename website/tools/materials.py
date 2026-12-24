"""Draws what the buttons and cards of the website are made of into
website/img/materials: boards of wood, slabs of stone and sheets of paper. CSS
uses them as border images, which keep their corners at any size.
    python website/tools/materials.py"""
import random
from pathlib import Path

folder = Path(__file__).resolve().parent.parent / "img" / "materials"
folder.mkdir(exist_ok=True)
n = lambda value: f"{value:.1f}".removesuffix(".0")
line = lambda points: "M" + "L".join(f"{n(x)} {n(y)}" for x, y in points)
shape = lambda points, fill, more="": f'<path d="{line(points)}Z" fill="{fill}"{more}/>'
stroke = lambda points, color, wide, more="": f'<path d="{line(points)}" fill="none" stroke="{color}" stroke-width="{wide}" stroke-linecap="round" stroke-linejoin="round"{more}/>'


def save(name, w, h, parts):
    (folder / f"{name}.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">{"".join(parts)}</svg>\n', encoding="utf-8", newline="\n")


def board(name, face, side, light, grain, nail):
    """A board, 240 x 60: its ends (24 wide) and rims (22 high) keep their size."""
    dice = random.Random(5)
    top = [(9, 3), (24, 2), (216, 2), (233, 4)]
    right = [(236, 14), (232, 22), (238, 34), (234, 44), (236, 51)]
    low = [(216, 53), (24, 53), (6, 52)]
    left = [(3, 42), (7, 33), (2, 22), (6, 13)]
    outline = [*top, *right, *low, *left]
    parts = [shape([(x, y + 5) for x, y in outline], side), shape([*right[1:], (236, 57), (6, 57), *left[:3]], side), shape(outline, face)]
    parts.append(stroke([(10, 5), (24, 4), (216, 4), (231, 6)], light, 2))
    for y, a, b in ((12, 34, 238), (19, 0, 180), (38, 0, 240), (46, 20, 226)):
        a, b = max(a, 8), min(b, 231)
        parts.append(stroke([(a, y + dice.uniform(-1, 1)), (24, y), (216, y), (b, y + dice.uniform(-2, 2))] if a < 24 and b > 216 else [(a, y), (b, y)], grain, 1.3))
    # Cracks at the sawn ends.
    parts += [stroke([(6, 33), (15, 31), (21, 32)], side, 1.6), stroke([(234, 23), (226, 25), (221, 24)], side, 1.6)]
    for x in (14, 226):
        for y in (12, 44):
            parts += [f'<circle cx="{x}" cy="{y + 0.8}" r="2.9" fill="{side}"/><circle cx="{x}" cy="{y}" r="2.3" fill="{nail}"/><circle cx="{x - 0.7}" cy="{y - 0.7}" r="0.8" fill="#fff" opacity="0.7"/>']
    save(name, 240, 60, parts)


def rim(dice, size, inset, rough, corner):
    """A square with a rough rim, straight where the corners end, at 48."""
    steps = [corner, 34, 48, 78, 104, 132, 162, 196, 222, 252, 266, size - corner]
    out = lambda at: inset if at in (48, 252) else inset + dice.uniform(-rough, rough)
    sides = [[(at, out(at)) for at in steps] for _ in range(4)]
    return [*sides[0], *((size - y, x) for x, y in sides[1]), *((size - x, size - y) for x, y in sides[2]), *((y, size - x) for x, y in sides[3])]


def slab(name, face, side, light, dark, crack, glow=None):
    """Stone, 300 x 300, with corners of 48."""
    dice = random.Random(11)
    outline = rim(dice, 300, 7, 2.6, 19)
    inner = [(150 + (x - 150) * 0.962, 150 + (y - 150) * 0.962 - 1) for x, y in outline]
    parts = [shape([(x, y + 5) for x, y in outline], side), shape(outline, light), shape([(x + (2 if x < 150 else 0), y + (3 if y < 150 else 0)) for x, y in outline], dark), shape(inner, face)]
    cracks = [[(12, 40), (22, 36), (27, 27), (38, 24)], [(27, 27), (24, 18)], [(290, 262), (277, 266), (271, 277), (258, 280), (254, 288)], [(271, 277), (276, 286)], [(262, 9), (266, 19), (277, 23)]]
    for points in cracks:
        if glow:
            parts.append(stroke(points, glow, 6, ' opacity="0.28"'))
        parts.append(stroke(points, crack, 2))
    # Small chips.
    for x, y in ((40, 40), (268, 38), (32, 268), (244, 270)):
        parts.append(shape([(x - 4, y), (x, y - 2.5), (x + 4, y + 1), (x, y + 2.5)], dark))
    save(name, 300, 300, parts)


def sheet(name, face, shade, fold):
    """Paper, torn off at its foot."""
    dice = random.Random(4)
    foot = [(x, 288 + (0 if x in (48, 252) else dice.uniform(-5, 4))) for x in range(292, 6, -8)]
    outline = [(9, 8), (48, 6), (252, 7), (291, 9), (293, 48), (292, 252), *foot, (7, 252), (8, 48)]
    parts = [shape([(x + 1, y + 6) for x, y in outline], "#0a2832", ' opacity="0.13"'), shape([(x, y + 2) for x, y in outline], shade), shape(outline, face)]
    # One corner is folded over.
    parts += [shape([(291, 9), (293, 34), (268, 8)], shade), shape([(268, 8), (293, 34), (271, 31)], fold)]
    save(name, 300, 300, parts)


board("wood-yellow", "#ffc93c", "#b97a12", "#ffe695", "#eeae22", "#6b4a1c")
board("wood-over", "#ffd45c", "#b97a12", "#fff0b8", "#f3b930", "#6b4a1c")
board("wood-dark", "#6d472b", "#38220f", "#94684a", "#5b3820", "#d8d2c4")
board("wood-dark-over", "#7e5434", "#38220f", "#a97a58", "#694327", "#d8d2c4")
slab("slate", "#333843", "#14161b", "#596274", "#252932", "#1b1e25")
slab("lava", "#372722", "#120b09", "#604840", "#271a16", "#ffb04a", "#ff6a1f")
sheet("paper", "#fbfaf4", "#d5d3c4", "#e9e6d6")
for file in sorted(folder.glob("*.svg")):
    print(f"{file.stem}: {file.stat().st_size / 1024:.1f} KB")
