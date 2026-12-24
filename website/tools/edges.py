"""Draws the edges between the parts of the front page into website/img/edges,
and the shapes of its pictures into website/img/shapes.
Each one shows what the part below it is about. They are masks: the color comes
from _edges.scss, and they repeat sideways without a seam.
    python website/tools/edges.py"""
import math
import random
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

site = Path(__file__).resolve().parent.parent
W, H = 1440, 72
n = lambda value: f"{value:.1f}".removesuffix(".0")


def polygon(points):
    return "M" + "L".join(f"{n(x)} {n(y)}" for x, y in points) + "Z"


def circle(x, y, r):
    return f"M{n(x - r)} {n(y)}a{n(r)} {n(r)} 0 1 1 {n(2 * r)} 0a{n(r)} {n(r)} 0 1 1 {n(-2 * r)} 0Z"


def box(x, y, w, h, r=0):
    r = min(r, w / 2, h / 2)
    if not r:
        return f"M{n(x)} {n(y)}h{n(w)}v{n(h)}h{n(-w)}Z"
    a = lambda dx, dy: f"a{n(r)} {n(r)} 0 0 1 {n(dx)} {n(dy)}"
    return f"M{n(x + r)} {n(y)}h{n(w - 2 * r)}{a(r, r)}v{n(h - 2 * r)}{a(-r, r)}h{n(2 * r - w)}{a(-r, -r)}v{n(2 * r - h)}{a(r, -r)}Z"


def ground(y):
    return box(-2, y, W + 4, H - y + 2)


def turned(points, angle, x, y):
    c, s = math.cos(angle), math.sin(angle)
    return [(x + px * c - py * s, y + px * s + py * c) for px, py in points]


def around(x, reach, draw):
    """What hangs over one side comes in again at the other."""
    parts = [draw(x)]
    if x < reach:
        parts.append(draw(x + W))
    if x > W - reach:
        parts.append(draw(x - W))
    return parts


def swell(x, waves):
    """A line without a seam, from -1 to 1."""
    return sum(size * math.sin(2 * math.pi * (count * x / W + shift)) for count, size, shift in waves)


def grass(dice):
    parts = [ground(62)]
    for index in range(230):
        x = index * W / 230 + dice.uniform(-3, 3)
        high = 20 + 14 * swell(x, [(3, 0.6, 0.1), (7, 0.5, 0.4)]) + dice.uniform(-8, 16)
        lean, wide = dice.uniform(-15, 17), dice.uniform(2.2, 4)
        blade = lambda x: f"M{n(x - wide)} 66Q{n(x - wide + lean * 0.2)} {n(64 - high * 0.6)} {n(x + lean)} {n(64 - high)}Q{n(x + wide + lean * 0.35)} {n(64 - high * 0.5)} {n(x + wide)} 66Z"
        parts += around(x % W, 24, blade)
    return parts


def clouds(dice):
    parts, x = [ground(60)], 0
    while x < W:
        r = dice.uniform(16, 38)
        y = 74 - r * dice.uniform(0.15, 0.6)
        parts += around(x, 40, lambda x: circle(x, y, r))
        x += r * dice.uniform(0.8, 1.25)
    return parts


def waves(dice):
    crests, x = [], 0
    while x < W - 70:
        crests.append((x, dice.uniform(12, 34)))
        x += dice.uniform(64, 128)
    crests.append((W, crests[0][1]))
    path = f"M0 {n(crests[0][1])}"
    for (a, top), (b, next_top) in zip(crests, crests[1:]):
        path += f"C{n(a + (b - a) * 0.12)} 62 {n(a + (b - a) * 0.7)} 66 {n(b)} {n(next_top)}"
    return [path + f"V{H + 2}H0Z"]


def drips(dice):
    """Hangs down: what is up here is down on the page."""
    path, x = "M-2 74V50", 0
    while x < W:
        long = dice.choice([26, 30, 40, 52])
        wide = min(dice.uniform(15, 30), 1.2 * long - 14)
        gap = dice.uniform(18, 46)
        if x + wide + gap > W - 40:
            gap = W - x - wide
        top, r = 50 - long, wide / 2
        path += f"H{n(x)}C{n(x + 3)} 50 {n(x + 4)} {n(46 - long * 0.2)} {n(x + 4)} {n(44 - long * 0.4)}V{n(top + r)}A{n(r - 4)} {n(r - 4)} 0 0 1 {n(x + wide - 4)} {n(top + r)}V{n(44 - long * 0.4)}C{n(x + wide - 4)} {n(46 - long * 0.2)} {n(x + wide - 3)} 50 {n(x + wide)} 50"
        x += wide + gap
    return [path + f"H{W + 2}V74Z"]


def bushes(dice):
    """Round bushes, with flowers that stand out of them."""
    parts, x = [ground(58)], 0
    while x < W:
        wide, high = dice.uniform(70, 150), dice.uniform(16, 34)
        for index in range(9):
            turn = math.pi * index / 8
            px, py, r = x - math.cos(turn) * wide / 2, 62 - math.sin(turn) * high, dice.uniform(9, 15)
            parts += around(px % W, 20, lambda x: circle(x, py, r))
        parts += around(x % W, 80, lambda x: f"M{n(x - wide / 2)} 74A{n(wide / 2)} {n(high + 12)} 0 0 1 {n(x + wide / 2)} 74Z")
        x += wide * dice.uniform(0.6, 1.2)
    for index in range(17):
        x, y, r = (index + dice.uniform(0.2, 0.8)) * W / 17, dice.uniform(9, 24), dice.uniform(3.2, 5)
        lean = dice.uniform(-8, 8)
        parts += around(x, 24, lambda x: f"M{n(x + lean - 1.2)} 66Q{n(x + lean)} {n(y + 24)} {n(x - 1)} {n(y)}H{n(x + 1)}Q{n(x + lean + 2)} {n(y + 24)} {n(x + lean + 1.6)} 66Z")
        for petal in range(5):
            turn = petal * math.tau / 5 + lean
            parts += around(x, 24, lambda x: circle(x + math.cos(turn) * r * 1.15, y + math.sin(turn) * r * 1.15, r * 0.78))
    return parts


def fence(dice):
    """Boards that somebody nailed on by hand."""
    parts, x = [ground(66), box(-2, 34, W + 4, 6), box(-2, 54, W + 4, 6)], 6
    count = 44
    for index in range(count):
        x = index * W / count + 4
        wide, top, lean = W / count - dice.uniform(6, 10), dice.uniform(8, 20), dice.uniform(-2.5, 2.5)
        kind = dice.randrange(3)
        head = [[(0, 8), (wide / 2, 0), (wide, 8)], [(0, 3), (wide * 0.7, 0), (wide, 7)], [(0, 6), (wide * 0.3, 0), (wide, 4)]][kind]
        parts.append(polygon([(x, 74), *((x + px + lean, top + py) for px, py in head), (x + wide, 74)]))
    return parts


def mushrooms(dice):
    parts, x = [ground(64)], 0
    while x < W - 20:
        size = dice.choice([0.5, 0.65, 0.9, 1.15, 1.4])
        wide, high, lean = 20 * size, min(36 * size, 62 - 19 * size), dice.uniform(-4, 4)
        def one(x):
            top = 66 - high
            stem = f"M{n(x - 4.5 * size)} 68Q{n(x - 2.5 * size)} {n(66 - high / 2)} {n(x + lean - 3.5 * size)} {n(top)}H{n(x + lean + 3.5 * size)}Q{n(x + 3.5 * size)} {n(66 - high / 2)} {n(x + 5.5 * size)} 68Z"
            cx = x + lean
            cap = f"M{n(cx - wide)} {n(top + 2)}C{n(cx - wide * 0.95)} {n(top - 15 * size)} {n(cx - wide * 0.4)} {n(top - 19 * size)} {n(cx)} {n(top - 19 * size)}C{n(cx + wide * 0.5)} {n(top - 19 * size)} {n(cx + wide * 0.95)} {n(top - 14 * size)} {n(cx + wide)} {n(top + 2)}Q{n(cx)} {n(top + 8 * size)} {n(cx - wide)} {n(top + 2)}Z"
            return stem + cap
        parts += around(x, 40, one)
        x += dice.uniform(22, 60) * (0.6 + size * 0.6)
    for index in range(70):
        x, lean, high = dice.uniform(0, W), dice.uniform(-6, 6), dice.uniform(6, 16)
        parts += around(x, 12, lambda x: f"M{n(x - 2)} 68Q{n(x)} {n(66 - high / 2)} {n(x + lean)} {n(66 - high)}Q{n(x + 3)} {n(66 - high / 2)} {n(x + 2.5)} 68Z")
    return parts


def pencils(dice):
    """Wooden pencils, some of them sharpened shorter than others."""
    parts, x, count = [ground(70)], 0, 62
    for index in range(count):
        x, wide = index * W / count + 2.5, W / count - 5
        top = 26 - 17 * swell(x, [(3, 0.6, 0.2), (7, 0.5, 0.3)]) + dice.uniform(-6, 8)
        top = max(3, min(top, 40))
        tip = wide * 0.2
        parts.append(polygon([(x + wide / 2 - tip, top + 5), (x + wide / 2, top), (x + wide / 2 + tip, top + 5)]))
        parts.append(f"M{n(x)} 74V{n(top + 20)}L{n(x + wide / 2 - tip - 0.7)} {n(top + 7)}H{n(x + wide / 2 + tip + 0.7)}L{n(x + wide)} {n(top + 20)}V74Z")
    return parts


def pines(dice):
    parts, x = [polygon([(x, 62 + 4 * swell(x, [(3, 1, 0)])) for x in range(0, W + 1, 24)] + [(W, 74), (0, 74)])], 0
    while x < W - 12:
        high, wide = dice.uniform(28, 62), dice.uniform(0.36, 0.5)
        def one(x):
            top, left, right = 68 - high, [], []
            for step in range(4):
                y = top + high * (step + 1) * 0.23
                reach = high * wide * (0.3 + 0.23 * step)
                left += [(x - reach, y), (x - reach * 0.45, y - 2)]
                right += [(x + reach, y + 1), (x + reach * 0.45, y - 1)]
            return polygon([(x, top), *right, (x + 2, 72), (x - 2, 72), *reversed(left)])
        parts += around(x, 34, one)
        x += dice.uniform(13, 40)
    return parts


def pixels(dice):
    size, parts = 12, []
    for column in range(W // size):
        x = column * size
        high = round(2.7 + 1.9 * swell(x, [(4, 0.55, 0), (9, 0.45, 0.3), (23, 0.25, 0.6)]) + dice.choice([-0.4, 0, 0, 0.4]))
        high = max(1, min(5, high))
        parts.append(box(x, H - high * size, size + 0.4, high * size + 2))
        if high < 4 and dice.random() < 0.1:
            parts.append(box(x, H - (high + 2) * size, size, size))
    return parts


def letters(dice):
    font = TTFont(site / "fonts/Hack-Regular-web.woff2")
    glyphs, names = font.getGlyphSet(), font.getBestCmap()
    size = 17
    scale = size / font["head"].unitsPerEm
    step = W / round(W / (glyphs[names[ord("M")]].width * scale))
    # From thin letters to thick ones, as in the game.
    order = [".:'", "clo;", "dxkO", "0XKN", "WMN#"]
    signs, parts = {}, []
    for column in range(round(W / step)):
        x = column * step
        high = 3.1 + 1.7 * swell(x, [(3, 0.6, 0.2), (8, 0.5, 0.7)]) + dice.uniform(-0.8, 0.8)
        for row in range(5):
            thick = high - row
            if thick <= 0:
                continue
            sign = dice.choice(order[min(4, int(thick * 1.7))])
            if sign not in signs:
                pen = SVGPathPen(glyphs, ntos=lambda value: n(value))
                glyphs[names[ord(sign)]].draw(TransformPen(pen, (scale, 0, 0, -scale, 0, 0)))
                signs[sign] = f'<path id="s{ord(sign)}" d="{pen.getCommands()}"/>'
            parts.append(f'<use href="#s{ord(sign)}" x="{n(x)}" y="{n(69 - row * 13.5)}"/>')
    # Every sign is drawn once and then used again.
    return f'<defs>{"".join(signs.values())}</defs>{"".join(parts)}<path d="{ground(56)}"/>'


def smoke(dice):
    parts, x = [ground(64)], 0
    while x < W:
        r = 14 + 11 * (1 + swell(x, [(5, 0.7, 0.2), (11, 0.4, 0.5)])) * dice.uniform(0.7, 1.1)
        y = 72 - r * 0.7
        parts += around(x, 40, lambda x: circle(x, y, r))
        if dice.random() < 0.55:
            up, small = dice.uniform(8, 30), dice.uniform(1.5, 5)
            parts += around((x + dice.uniform(-20, 20)) % W, 8, lambda x: circle(x, up, small))
        x += r * 0.95
    return parts


def bricks(dice):
    wide, high, gap = 48, 17, 2.5
    parts = []
    for row in range(4):
        for index in range(W // wide):
            x = index * wide + (row % 2) * wide / 2
            top = 2.3 + 1.6 * swell(x, [(3, 0.7, 0.35), (7, 0.5, 0.1)])
            if row <= top or row == 0:
                brick = lambda x: box(x + gap / 2, H - (row + 1) * (high + gap) + gap, wide - gap, high, 2)
                parts += around(x, 0, brick) + ([brick(x - W)] if x + wide > W else [])
            elif row - top < 1.3 and dice.random() < 0.42:
                corners = [(-22, -8), (22, -8), (22, 8), (-22, 8)]
                parts.append(polygon(turned(corners, dice.uniform(-0.6, 0.6), min(W - 30, max(30, x + 24)), H - (row + 0.55) * (high + gap) - 3)))
    return [box(-2, 70, W + 4, 4), *parts]


def devices(dice):
    screen = lambda x: [box(x, 16, 74, 42, 5), box(x + 32, 56, 10, 9), box(x + 20, 63, 34, 6, 3)]
    laptop = lambda x: [box(x + 8, 30, 58, 34, 4), polygon([(x, 65), (x + 74, 65), (x + 69, 72), (x + 5, 72)])]
    phone = lambda x: [box(x, 30, 21, 40, 5)]
    tablet = lambda x: [box(x, 22, 38, 48, 5)]
    pad = lambda x: [box(x, 44, 50, 20, 10), circle(x + 10, 61, 9), circle(x + 40, 61, 9)]
    things = [(screen, 74), (phone, 21), (laptop, 74), (pad, 50), (tablet, 38), (phone, 21), (screen, 74), (laptop, 74), (tablet, 38), (pad, 50), (phone, 21), (screen, 74), (laptop, 74), (phone, 21)]
    free = (W - sum(wide for _, wide in things)) / len(things)
    parts, x = [ground(68)], free / 2
    for draw, wide in things:
        parts += draw(x)
        x += wide + free
    return parts


def hills(dice):
    line = [(x, 40 + 26 * swell(x, [(2, 0.6, 0.1), (5, 0.4, 0.45)])) for x in range(0, W + 1, 12)]
    flags = []
    for x in (228, 804, 1260):
        y = 40 + 26 * swell(x, [(2, 0.6, 0.1), (5, 0.4, 0.45)])
        flags += [box(x, y - 28, 2.6, 34), polygon([(x + 2, y - 28), (x + 21, y - 21), (x + 2, y - 14)])]
    return [polygon([*line, (W, H + 2), (0, H + 2)]), *flags]


def gems(dice):
    # The faces of the logo's gem, with a fine gap between them.
    crown = [[(-20, -4), (-12, -16), (-6, -4)], [(-12, -16), (0, -16), (-6, -4)], [(0, -16), (12, -16), (6, -4)], [(0, -16), (6, -4), (-6, -4)], [(12, -16), (20, -4), (6, -4)]]
    below = [[(-20, -4), (-6, -4), (0, 20)], [(-6, -4), (6, -4), (0, 20)], [(6, -4), (20, -4), (0, 20)]]
    parts, x = [ground(62)], 0
    while x < W - 20:
        size, angle = dice.uniform(0.75, 1.5), dice.uniform(-0.75, 0.75)
        y = 62 - 11 * size + dice.uniform(-2, 9)
        for face in crown + below:
            cx, cy = sum(p[0] for p in face) / 3, sum(p[1] for p in face) / 3
            small = [((cx + (px - cx) * 0.9) * size, (cy + (py - cy) * 0.9) * size) for px, py in face]
            parts += around(x, 34, lambda x: polygon(turned(small, angle, x, y)))
        x += dice.uniform(30, 66) * size
    return parts


for seed, draw in enumerate([grass, clouds, waves, drips, bushes, fence, mushrooms, pixels, letters, smoke, bricks, pencils, pines, devices, hills, gems]):
    drawn = draw(random.Random(seed + 7))
    if not isinstance(drawn, str):
        drawn = f'<path d="{"".join(drawn)}"/>'
    file = site / "img/edges" / f"{draw.__name__}.svg"
    file.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">{drawn}</svg>\n', encoding="utf-8", newline="\n")
    print(f"{file.stem}: {file.stat().st_size / 1024:.1f} KB")


# Shapes for pictures. They are stretched over the whole picture, whatever its
# size, so the drawing is only rough at the rim.
SW, SH = 1000, 600


def rim(step):
    """Points around the picture with the direction that leads out of it."""
    for x in range(0, SW, step): yield x, 0, 0, -1
    for y in range(0, SH, step): yield SW, y, 1, 0
    for x in range(SW, 0, -step): yield x, SH, 0, 1
    for y in range(SH, 0, -step): yield 0, y, -1, 0


def torn(dice):
    """Paper that was torn by hand."""
    points, slow = [], 12
    for x, y, dx, dy in rim(10):
        slow = min(26, max(5, slow + dice.uniform(-5, 5)))
        deep = slow + dice.uniform(-3.5, 3.5)
        points.append((min(max(x, 14), SW - 14) - dx * (deep - 14 * abs(dx)), min(max(y, 14), SH - 14) - dy * (deep - 14 * abs(dy))))
    return [polygon(points)]


def leaves(dice):
    """A frame of leaves that point outwards."""
    parts = [box(66, 66, SW - 132, SH - 132, 20)]
    for x, y, dx, dy in rim(25):
        for _ in range(2):
            long, wide = dice.uniform(48, 74), dice.uniform(12, 18)
            px = min(max(x + dice.uniform(-9, 9), 76), SW - 76)
            py = min(max(y + dice.uniform(-9, 9), 76), SH - 76)
            angle = math.atan2(py - SH / 2 + dy * 500, px - SW / 2 + dx * 500) + dice.uniform(-0.6, 0.6)
            a, b, tip = turned([(long * 0.45, -wide), (long * 0.45, wide), (long, 0)], angle, px, py)
            parts.append(f"M{n(px)} {n(py)}Q{n(a[0])} {n(a[1])} {n(tip[0])} {n(tip[1])}Q{n(b[0])} {n(b[1])} {n(px)} {n(py)}Z")
    return parts


def boards(dice):
    """Five boards of a sign, sawn off by eye."""
    left, right, count = [], [], 5
    for index in range(count):
        a, b = 4 + index * (SH - 8) / count, 4 + (index + 1) * (SH - 8) / count
        x, slant = dice.uniform(6, 40), dice.uniform(-7, 7)
        left += [(x, a + 3), (x + slant, b - 3)]
        x, slant = SW - dice.uniform(6, 40), dice.uniform(-7, 7)
        right += [(x, a + 3), (x + slant, b - 3)]
    return [polygon([(left[0][0] + 6, 5), (SW / 2, 9), (right[0][0] - 6, 3), *right, (SW / 2, SH - 8), *reversed(left)])]


def brush(dice):
    """Broad strokes of a brush, one under the other."""
    parts, count = [], 9
    for index in range(count):
        high = SH / count
        y, a, b = index * high, dice.uniform(4, 60), SW - dice.uniform(4, 60)
        over = 14
        parts.append(f"M{n(a + 26)} {n(max(3, y - over))}C{n(SW * 0.35)} {n(max(0, y - over - 5))} {n(SW * 0.7)} {n(max(6, y - over + 4))} {n(b - 18)} {n(max(3, y - over))}Q{n(b + 14)} {n(y + high * 0.4)} {n(b - 10)} {n(min(SH - 4, y + high + over))}C{n(SW * 0.6)} {n(min(SH, y + high + over + 4))} {n(SW * 0.3)} {n(min(SH - 7, y + high + over - 4))} {n(a + 14)} {n(min(SH - 3, y + high + over))}Q{n(a - 16)} {n(y + high * 0.5)} {n(a + 26)} {n(max(3, y - over))}Z")
    return parts


(site / "img/shapes").mkdir(exist_ok=True)
for seed, draw in enumerate([torn, leaves, boards, brush]):
    file = site / "img/shapes" / f"{draw.__name__}.svg"
    file.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {SW} {SH}" preserveAspectRatio="none"><path d="{"".join(draw(random.Random(seed + 3)))}"/></svg>\n', encoding="utf-8", newline="\n")
    print(f"{file.stem}: {file.stat().st_size / 1024:.1f} KB")
