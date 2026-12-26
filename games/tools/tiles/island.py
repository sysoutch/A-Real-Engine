"""The tiles of worlds that are seen from above: an island with grass, sand,
paths, roads and walls. build.py draws them."""

import numpy as np

from build import EARTH, GRASS, STONE, WOOD, box, bricks_of, cloudy, color, line, mix, noise, step

COLUMNS, ROWS = 10, 10

SAND = [color("f6dfa4"), color("e6c583"), color("c79d5e")]
SEA = [color("5cc7dc"), color("36a3c6"), color("2784ae")]
SNOW = [color("fbfdff"), color("dfeaf6"), color("a9bfd9")]
ICE = [color("9fb4d0"), color("6f86a8"), color("465b7e")]
ROAD = [color("5b5f6a"), color("4c505b"), color("3a3d47")]
SLAB = [color("b9b3a6"), color("948e84"), color("645f5a")]


def air(kind, x, y, r):
    """How far the outside is away for the five cells of a shape. `r` is how
    round its corners are."""
    up, down, left, right = y, 1 - y, x, 1 - x
    if kind == 0:
        near_x, near_y = np.minimum(left, right), np.minimum(up, down)
        corner = r - np.hypot(np.maximum(r - near_x, 0), np.maximum(r - near_y, 0))
        return np.where((near_x < r) & (near_y < r), corner, np.minimum(near_x, near_y))
    if kind == 1:
        return np.minimum(left, right)
    if kind == 2:
        return np.minimum(up, down)
    if kind == 3:
        near_x, near_y = np.minimum(left, right), np.minimum(up, down)
        return np.hypot(near_x, near_y)
    return np.full_like(x, 9.0)


def rough(p, d, inset, much, seed, times=8):
    """An uneven edge that goes on in the next tile."""
    return d - inset - much * (noise(p.x, p.y, times, seed) - 0.5) * 2


def blades(p, seed, count, tones, d):
    """Little leaves all over, that also go on in the next tile."""
    random = np.random.default_rng(seed)
    for _ in range(count):
        cx, cy = random.random(2)
        tall, lean = 0.05 + random.random() * 0.05, (random.random() - 0.5) * 0.07
        tone = tones[random.integers(len(tones))]
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                if not (-0.15 < cx + dx < 1.15 and -0.15 < cy + dy < 1.15):
                    continue
                at = (cx + dx, cy + dy)
                inside = line(p.x, p.y, at, (at[0] + lean, at[1] - tall), max(0.011, 0.4 / p.size), max(0.003, 0.3 / p.size))
                p.shade(step(-0.006, 0.002, np.minimum(inside, d)) * 0.7, tone)


def ground(tones, seed, edge, r=0.42):
    """A soft surface with an edge that lies a little higher than what is around."""
    def of(kind, variant):
        def draw(p):
            d = rough(p, air(kind, p.x, p.y, r), 0.07, 0.035, seed)
            # Its shadow on what is below.
            p.fill(d + 0.045, edge)
            p.alpha *= np.where(d < 0, 0.55, 1.0)
            cloud = cloudy(p.x, p.y, seed + 1)
            rgb = mix(tones[1], tones[0], step(0.35, 0.7, cloud) * 0.55)
            rgb = mix(rgb, tones[2], step(0.42, 0.25, cloud) * 0.22)
            p.fill(d, rgb, cloud * 0.03)
            p.alpha = np.maximum(p.alpha, step(-p.soft, p.soft, d))
            return d
        return draw
    return of


def turf(kind, variant):
    base = ground([color("84c14b"), color("6cb040"), color("4d9238")], 211, GRASS[2] * 0.7)(kind, variant)

    def draw(p):
        d = base(p)
        p.shade(step(0.07, 0.0, d) * step(-0.01, 0.0, d) * 0.55, GRASS[2])
        p.shade(step(0.10, 0.07, d) * step(0.04, 0.07, d) * 0.4, GRASS[0])
        blades(p, 221 + variant, 20, [GRASS[0], GRASS[2], GRASS[0] * 1.05], d - 0.05)
    return draw


def beach(kind, variant):
    base = ground(SAND, 231, SAND[2], 0.45)(kind, variant)

    def draw(p):
        d = rough(p, air(kind, p.x, p.y, 0.45), 0.07, 0.035, 231)
        base(p)
        # Ripples, and the wet part near the water.
        wave = np.sin(2 * np.pi * (p.y * 5 + 0.35 * np.sin(2 * np.pi * p.x)))
        p.shade(step(0.55, 1.0, wave) * 0.16, SAND[2])
        p.shade(step(0.16, 0.05, d) * 0.45, SAND[2])
        # Foam around it.
        foam = 0.02 - np.abs(d + 0.022)
        p.fill(foam, color("f4fcff"), 0.02)
    return draw


def path(kind, variant):
    base = ground([color("c89a66"), color("b28352"), color("8f653f")], 241, EARTH[1], 0.4)(kind, variant)

    def draw(p):
        d = base(p)
        p.shade(step(0.12, 0.0, d) * step(-0.01, 0.0, d) * 0.4, EARTH[1])
        random = np.random.default_rng(247 + variant)
        for _ in range(5):
            cx, cy = 0.15 + random.random(2) * 0.7
            size = 0.02 + random.random() * 0.025
            stone = (1 - np.hypot((p.x - cx) / size / 1.3, (p.y - cy) / size)) * size
            p.shade(step(-0.025, 0.0, stone - 0.004) * 0.35 * (d > 0), EARTH[2])
            light = step(0.8, -0.8, (p.y - cy) / size)
            p.fill(np.minimum(stone, d - 0.03), mix(color("a98a6a"), color("e0c7a0"), light), 0.08)
    return draw


def road(kind, variant):
    def draw(p):
        d = air(kind, p.x, p.y, 0.45) - 0.03
        p.fill(d, ROAD[2], 0.0)
        grain = noise(p.x, p.y, 32, 251) * 0.6 + cloudy(p.x, p.y, 252) * 0.4
        p.fill(d - 0.02, mix(ROAD[1], ROAD[0], step(0.35, 0.7, grain) * 0.8), grain * 0.02)
        # A white line along its edge.
        p.shade(step(0.012, 0.0, np.abs(d - 0.13) - 0.03) * (0.85 - 0.3 * step(0.6, 0.75, grain)), color("f2efe6"))
    return draw


def slabs(kind, variant):
    def draw(p):
        d = air(kind, p.x, p.y, 0.06)
        p.fill(d, SLAB[2] * 0.85)
        inside, own, along = bricks_of(p.x, p.y, 1, 2, 0.014, 261 + variant)
        cloud = cloudy(p.x, p.y, 262)
        rgb = mix(SLAB[1], SLAB[0], 0.2 + own * 0.5 + (cloud - 0.5) * 0.4)
        rgb = mix(rgb, SLAB[0] * 1.08, step(0.12, 0.03, along) * 0.5)
        p.fill(np.minimum(inside, d), rgb, 0.04 * np.sqrt(np.clip(inside / 0.05, 0, 1)) + cloud * 0.01)
        p.shade(step(0.16, 0.0, d) * 0.45, SLAB[2] * 0.7)
    return draw


FRONT = 0.42  # so much of a tile is the side of a wall that one sees


def rampart(tones, top, seed):
    """A wall. Where it ends towards the viewer, one sees its stones."""
    def of(kind, variant):
        def draw(p):
            x, y = p.x, p.y
            d = air(kind, x, y, 0.12)
            p.fill(d, tones[2] * 0.6)
            open_below = kind in (0, 2)
            front = y - (1 - FRONT) if open_below else np.full_like(y, -9.0)
            # The stones of its side.
            inside, own, along = bricks_of(x, (y - (1 - FRONT)) / 0.84 + 0.0, 2, 4, 0.016, seed)
            rgb = mix(tones[1], tones[0], own * 0.55)
            rgb = mix(rgb, tones[0] * 1.1, step(0.3, 0.05, along) * 0.45)
            rgb = mix(rgb, tones[2], step(0.7, 1.0, along) * 0.45)
            p.fill(np.minimum(np.minimum(inside, front), d), rgb * 0.86, 0.06 * np.sqrt(np.clip(inside / 0.05, 0, 1)))
            p.shade(step(0.11, 0.0, front) * (front > 0) * 0.6, tones[2] * 0.5)
            p.shade(step(0.12, 0.0, 1 - y) * (front > 0) * 0.45, tones[2] * 0.5)
            # What one walks on, on top.
            cap = np.minimum(d, -front if open_below else 9.0)
            top(p, cap, tones, seed)
        return draw
    return of


def paved(p, cap, tones, seed):
    p.fill(cap, tones[2] * 0.8, 0.1)
    inside, own, along = bricks_of(p.x, p.y, 2, 2, 0.014, seed + 5)
    grain = cloudy(p.x, p.y, seed + 7)
    rgb = mix(tones[1], tones[0], 0.45 + own * 0.5 + (grain - 0.5) * 0.4)
    rgb = mix(rgb, tones[0] * 1.16, step(0.10, 0.03, along) * 0.6)
    p.fill(np.minimum(inside, cap - 0.015), rgb * 1.08, 0.16 + 0.05 * np.sqrt(np.clip(inside / 0.05, 0, 1)))
    # Moss in the gaps.
    p.shade(step(0.60, 0.78, noise(p.x, p.y, 6, seed + 9)) * step(0.0, 0.03, cap) * 0.6, GRASS[1])
    p.shade(step(0.05, 0.0, cap) * step(-0.004, 0.0, cap) * 0.35, tones[0] * 1.25)


def snowy(p, cap, tones, seed):
    # It hangs over the edge a little.
    wave = 0.035 * (1 + np.sin(2 * np.pi * (p.x * 3 + 0.2)))
    d = cap + np.where(p.y > 0.5, wave, 0.0)
    p.shade(step(-0.07, 0.0, d) * 0.4, tones[2] * 0.6)
    cloud = cloudy(p.x, p.y, seed + 7)
    rgb = mix(SNOW[1], SNOW[0], step(0.3, 0.7, cloud))
    p.fill(d, mix(rgb, SNOW[2] * 0.86, step(0.16, 0.0, d) * 0.9), 0.2 * np.sqrt(np.clip(d / 0.12, 0, 1)))


def snow(kind, variant):
    base = ground(SNOW, 271, SNOW[2] * 0.8)(kind, variant)

    def draw(p):
        d = base(p)
        p.shade(step(0.10, 0.0, d) * step(-0.01, 0.0, d) * 0.5, SNOW[2])
        sparkle = noise(p.x, p.y, 40, 277 + variant)
        p.shade(step(0.93, 0.98, sparkle) * (d > 0.05), color("ffffff"))
    return draw


def sea(frame):
    def draw(p):
        turn = 2 * np.pi * frame / 4
        cloud = cloudy(p.x + 0.03 * np.sin(turn), p.y + 0.03 * np.cos(turn), 281)
        p.fill(np.ones_like(p.x), mix(SEA[2], SEA[1], step(0.25, 0.7, cloud)), 0.0)
        # Light that plays on it, in thin bent lines.
        bend = 0.09 * np.sin(2 * np.pi * p.x + turn) + 0.05 * np.sin(4 * np.pi * p.y - turn)
        a = np.abs(np.sin(np.pi * (p.x * 2 + bend + p.y)))
        b = np.abs(np.sin(np.pi * (p.y * 2 - bend - p.x)))
        p.shade(step(0.13, 0.02, np.minimum(a, b)) * 0.28, SEA[0] * 1.1)
    return draw


def planks(kind, variant):
    def draw(p):
        d = air(kind, p.x, p.y, 0.05) - 0.03
        p.fill(d, WOOD[2] * 0.7)
        row = np.floor(p.y * 4)
        along = p.y * 4 - row
        inside = np.minimum(np.minimum(along, 1 - along) / 4 - 0.012, d)
        grain = noise(p.x * 0.5, p.y * 2, 8, 291)
        own = np.array([0.2, 0.55, 0.35, 0.7])[row.astype(int) % 4]
        rgb = mix(WOOD[1], WOOD[0], own + (grain - 0.5) * 0.5)
        p.fill(inside, mix(rgb, WOOD[0] * 1.12, step(0.25, 0.08, along) * 0.6), 0.05 * np.sqrt(np.clip(inside / 0.04, 0, 1)))
    return draw


# ------------------------------------------------------------ single things

def leaves(tones, seed):
    """A tuft seen from above and a little from the front."""
    def draw(p):
        random = np.random.default_rng(seed)
        least = 0.55 / p.size
        p.fill(0.17 - np.hypot(p.x - 0.5, (p.y - 0.66) * 2.2), GRASS[2] * 0.6)
        p.alpha *= 0.4
        for index in range(9):
            cx = 0.5 + (index - 4) * 0.035
            lean = (index - 4) * 0.055 + (random.random() - 0.5) * 0.05
            tall = 0.24 + random.random() * 0.14 - abs(index - 4) * 0.02
            tone = tones[index % len(tones)]
            blade = line(p.x, p.y, (cx, 0.68), (cx + lean, 0.68 - tall), max(0.022, least), max(0.004, least))
            p.fill(blade, mix(GRASS[2], tone, step(0.0, tall, 0.68 - p.y)), 0.05)
    return draw


def flowers(petal, middle, seed):
    def draw(p):
        random = np.random.default_rng(seed)
        leaves([GRASS[1], GRASS[0]], seed)(p)
        for cx, cy in ((0.33, 0.40), (0.62, 0.32), (0.52, 0.55)):
            cx, cy = cx + (random.random() - 0.5) * 0.08, cy + (random.random() - 0.5) * 0.06
            far = np.hypot(p.x - cx, (p.y - cy) * 1.15)
            edge = 0.062 + 0.022 * np.cos(np.arctan2(p.y - cy, p.x - cx) * 5 + seed)
            p.fill(edge - far, mix(petal, petal * 0.75, step(-0.05, 0.07, p.y - cy)), 0.1)
            p.fill(0.024 - far, middle, 0.14)
    return draw


def pebbles(tones, seed):
    def draw(p):
        random = np.random.default_rng(seed)
        for _ in range(5):
            cx, cy = 0.22 + random.random(2) * 0.56
            w = 0.05 + random.random() * 0.07
            h = w * 0.72
            d = (1 - np.hypot((p.x - cx) / w, (p.y - cy) / h)) * h
            light = step(0.9, -0.9, (p.y - cy) / h + (p.x - cx) / w * 0.5)
            p.fill(d, mix(tones[2], tones[0] * 1.06, light), 0.12 * np.sqrt(np.clip(d / h, 0, 1)))
    return draw


def curb(p):
    """Red and white, at the edge of a road."""
    d = box(p.x, p.y, 0.5, 0.5, 0.5, 0.14, 0.03)
    tone = np.where(((p.x * 2) % 1 < 0.5)[..., None], color("e0473c"), color("f5f1e8"))
    p.fill(d, tone * (1 - 0.18 * step(0.5, 0.64, p.y))[..., None], 0.05)


def barrier(kind, variant):
    """Red and white blocks around a race track."""
    def draw(p):
        x, y = p.x, p.y
        d = air(kind, x, y, 0.12) - 0.05
        p.fill(d + 0.04, color("2c3040"))
        p.alpha *= np.where(d < 0, 0.6, 1.0)
        stripe = ((x + y) % 1) < 0.5
        tone = np.where(stripe[..., None], color("e2483d"), color("f6f2ea"))
        open_below = kind in (0, 2)
        front = y - 0.62 if open_below else np.full_like(y, -9.0)
        p.fill(np.minimum(d, front), tone * 0.68, 0.05)
        p.fill(np.minimum(d, -front if open_below else 9.0), tone, 0.12)
        p.shade(step(0.09, 0.0, d) * step(-0.01, 0.0, d) * (front < 0) * 0.35, color("ffffff"))
    return draw


def dash(p):
    """In the middle of a road that goes up."""
    d = box(p.x, p.y, 0.5, 0.5, 0.06, 0.30, 0.03)
    grain = noise(p.x, p.y, 32, 351)
    p.fill(d, color("f2efe6") * 0.94)
    p.alpha *= 0.9 - 0.3 * step(0.6, 0.8, grain)


def start(p):
    squares = (np.floor(p.x * 4) + np.floor(p.y * 4)) % 2
    p.fill(np.minimum(p.y, 1 - p.y) - 0.0, np.where(squares[..., None] > 0, color("f4f1ea"), color("23262e")))


def shadow(p):
    """Under figures and things."""
    p.fill(np.ones_like(p.x), color("101c22"))
    p.alpha = np.clip(1 - np.hypot((p.x - 0.5) / 0.5, (p.y - 0.5) / 0.5), 0, 1) ** 0.8 * 0.55


def everything():
    cells = {}
    wall = rampart(STONE, paved, 301)
    castle = rampart(ICE, snowy, 311)
    for kind in range(5):
        for variant in range(2):
            cells[kind, variant] = turf(kind, variant)
            cells[5 + kind, variant] = beach(kind, variant)
            cells[kind, 2 + variant] = path(kind, variant)
            cells[5 + kind, 4 + variant] = snow(kind, variant)
            cells[kind, 4 + variant] = slabs(kind, variant)
        cells[5 + kind, 2] = road(kind, 0)
        cells[5 + kind, 3] = planks(kind, 0)
        cells[kind, 6] = wall(kind, 0)
        cells[5 + kind, 6] = castle(kind, 0)
        cells[kind, 9] = barrier(kind, 0)
    for frame in range(4):
        cells[frame, 7] = sea(frame)
    cells.update({
        (4, 7): leaves([GRASS[1], GRASS[0]], 1), (4, 8): leaves([GRASS[0], GRASS[1]], 2),
        (5, 7): flowers(color("ff8fb0"), color("ffe58a"), 3), (5, 8): flowers(color("fff6e8"), color("ffc94f"), 4),
        (6, 7): flowers(color("8fa9ff"), color("fff1a8"), 5), (6, 8): flowers(color("ffb347"), color("9a4b2c"), 6),
        (7, 7): pebbles(STONE, 7), (7, 8): pebbles(STONE, 8),
        (8, 7): curb, (9, 7): dash, (9, 8): start, (8, 8): shadow,
    })
    return cells


TILESET = """(
    image: "tiles/island.png",
    tile: (128, 128),
    tiles: [
        (name: "grass", at: (0, 0), joins: Quarters, variants: 2),
        (name: "sand", at: (5, 0), joins: Quarters, variants: 2),
        (name: "path", at: (0, 2), joins: Quarters, variants: 2),
        (name: "road", at: (5, 2), joins: Quarters),
        (name: "planks", at: (5, 3), joins: Quarters),
        (name: "slabs", at: (0, 4), joins: Quarters, variants: 2),
        (name: "snow", at: (5, 4), joins: Quarters, variants: 2),
        (name: "wall", at: (0, 6), solid: Full, joins: Quarters),
        (name: "snowy wall", at: (5, 6), solid: Full, joins: Quarters),
        (name: "water", at: (0, 7), frames: 4, speed: 3.0),
        (name: "tuft", at: (4, 7), variants: 2),
        (name: "flowers", at: (5, 7), variants: 2),
        (name: "blossoms", at: (6, 7), variants: 2),
        (name: "pebbles", at: (7, 7), variants: 2),
        (name: "curb", at: (8, 7)),
        (name: "shadow", at: (8, 8)),
        (name: "dash", at: (9, 7)),
        (name: "start", at: (9, 8)),
        (name: "barrier", at: (0, 9), solid: Full, joins: Quarters),
    ],
)
"""
