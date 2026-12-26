"""Draws the tiles that new levels are painted with, in both styles and with
the directions their parts face:

    python games/tools/tiles/build.py [folder for a preview]

Writes meadow.png, meadow_normal.png, meadow_pixel.png and meadow.tileset.ron to
crates/real_editor/templates/tiles, and the same for `island`, whose tiles are seen
from above (island.py). Every tile is a few formulas, so it can be made at any size.
"""

import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "crates/real_editor/templates/tiles"
SIZE = 128  # of a tile in the smooth picture
NORMAL = 64  # and in the one with its directions
PIXEL = 16  # and in pixel art
FINE = 3  # so many looks per pixel and direction
COLUMNS, ROWS = 10, 7


def color(text):
    return np.array([int(text[i : i + 2], 16) / 255 for i in (0, 2, 4)])


def mix(a, b, part):
    part = np.clip(part, 0, 1)[..., None]
    return a * (1 - part) + b * part


def step(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def noise(x, y, times, seed):
    """Soft noise that starts anew after every tile, from 0 to 1."""
    lattice = np.random.default_rng(seed).random((times, times))
    x, y = x * times, y * times
    left, top = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = step(0, 1, x - left), step(0, 1, y - top)
    at = lambda dx, dy: lattice[(top + dy) % times, (left + dx) % times]
    upper = at(0, 0) * (1 - fx) + at(1, 0) * fx
    lower = at(0, 1) * (1 - fx) + at(1, 1) * fx
    return upper * (1 - fy) + lower * fy


def cloudy(x, y, seed):
    return noise(x, y, 4, seed) * 0.6 + noise(x, y, 8, seed + 1) * 0.3 + noise(x, y, 16, seed + 2) * 0.1


class Paint:
    """One tile while it is painted. X goes right and Y goes down, from 0 to 1."""

    def __init__(self, size):
        rim = 4
        count = (size + 2 * rim) * FINE
        line = (np.arange(count) + 0.5) / FINE / size - rim / size
        self.x, self.y = np.meshgrid(line, line)
        self.rgb = np.zeros((count, count, 3))
        self.alpha = np.zeros((count, count))
        self.high = np.zeros((count, count))
        self.size, self.rim = size, rim
        self.soft = 1.0 / size

    def fill(self, inside, rgb, high=None):
        """`inside` is how far a place is inside of a shape."""
        part = step(-self.soft * 0.5, self.soft * 0.5, inside)
        rgb = np.broadcast_to(rgb, self.rgb.shape)
        self.rgb = mix(self.rgb, rgb, np.where(self.alpha > 0, part, 1.0 * (part > 0)))
        self.alpha = np.maximum(self.alpha, part)
        if high is not None:
            self.high = self.high * (1 - part) + high * part

    def shade(self, part, rgb):
        """Only on what is there already."""
        self.rgb = mix(self.rgb, np.broadcast_to(rgb, self.rgb.shape), part)

    def picture(self):
        """Color and alpha, and the directions, both without the rim."""
        def small(values):
            shape = self.size + 2 * self.rim
            values = values.reshape(shape, FINE, shape, FINE, -1).mean(axis=(1, 3))
            return values[self.rim : -self.rim, self.rim : -self.rim]

        alpha = small(self.alpha)
        rgb = small(self.rgb * self.alpha[..., None]) / np.maximum(alpha, 1e-4)
        gap = 1.0 / FINE / self.size
        down, right = np.gradient(self.high, gap)
        ahead = np.stack([-right, down, np.ones_like(right)], axis=-1)
        ahead /= np.linalg.norm(ahead, axis=-1, keepdims=True)
        return np.concatenate([rgb, alpha], axis=-1), small(ahead)


# ----------------------------------------------------------------- ground

GRASS = [color("9fd84f"), color("5fae3a"), color("37822f")]
EARTH = [color("a56f42"), color("7f5234"), color("5c3a28")]
STONE = [color("a9b4c2"), color("7c8798"), color("4f586a")]
WALL = [color("6c6a84"), color("4d4c66"), color("36354b")]
WOOD = [color("d79a58"), color("a96c38"), color("6f4224")]


def air(kind, x, y):
    """How far the air is away for the five cells that shapes are made of: to
    the top, and in any direction. Between them, corners are round."""
    far = np.full_like(x, 9.0)
    up, down, left, right = y, 1 - y, x, 1 - x
    if kind == 0:
        near_x, near_y = np.minimum(left, right), np.minimum(up, down)
        r = 0.2
        corner = r - np.hypot(np.maximum(r - near_x, 0), np.maximum(r - near_y, 0))
        inner = np.minimum(near_x, near_y)
        around = np.where((near_x < r) & (near_y < r), corner, inner)
        # Below round corners, grass follows them.
        bend = r - np.sqrt(np.maximum(r * r - np.maximum(r - near_x, 0) ** 2, 0))
        return up - bend, around
    if kind == 1:
        return far, np.minimum(left, right)
    if kind == 2:
        return up, np.minimum(up, down)
    if kind == 3:
        upper = np.minimum(np.hypot(left, up), np.hypot(right, up))
        lower = np.minimum(np.hypot(left, down), np.hypot(right, down))
        return upper, np.minimum(upper, lower)
    return far, far


PEBBLES = [
    [(0.27, 0.62, 0.075, 0.05), (0.70, 0.78, 0.06, 0.045), (0.60, 0.45, 0.035, 0.03)],
    [(0.36, 0.80, 0.055, 0.04), (0.74, 0.56, 0.085, 0.055)],
    [(0.22, 0.47, 0.04, 0.03), (0.52, 0.68, 0.05, 0.04), (0.80, 0.85, 0.04, 0.03)],
]


def earth(p, variant, d):
    x, y = p.x, p.y
    cloud = cloudy(x, y, 11)
    rgb = mix(EARTH[1], EARTH[0], step(0.45, 0.75, cloud) * 0.24)
    rgb = mix(rgb, EARTH[2], step(0.55, 0.25, cloud) * 0.24)
    p.fill(d, rgb, cloud * 0.02)
    for cx, cy, w, h in PEBBLES[variant]:
        inside = (1 - np.hypot((x - cx) / w, (y - cy) / h)) * h
        p.shade(step(-0.03, 0.005, inside - 0.004) * 0.5, EARTH[2])
        light = step(0.6, -0.6, (y - cy) / h + (x - cx) / w * 0.5)
        p.fill(np.minimum(inside, d), mix(EARTH[1] * 0.95, color("c79a6c"), light), np.sqrt(np.maximum(inside, 0)) * 0.12)
    # The rim towards the air.
    p.shade(step(0.16, 0.0, d) * 0.55, EARTH[2] * 0.85)


def lawn(p, top, d, most=1.0):
    """Grass that hangs down over what is below `top`."""
    x = p.x
    wave = np.abs(np.sin(np.pi * (x * 4 + 0.12 * np.sin(2 * np.pi * x))))
    long = np.minimum(0.20 + 0.10 * wave + 0.03 * np.sin(2 * np.pi * x + 1.0), most)
    p.shade(step(long + 0.10, long, top) * 0.6, EARTH[2] * 0.7)
    part = step(0, 1, top / long)
    rgb = mix(GRASS[0], GRASS[1], step(0.12, 0.42, part))
    rgb = mix(rgb, GRASS[2], step(0.55, 1.0, part) * 0.85)
    blades = noise(x, top * 0.4, 16, 5)
    rgb = mix(rgb, GRASS[0], step(0.62, 0.9, blades) * step(0.9, 0.2, part) * 0.35)
    p.fill(np.minimum(long - top, d), rgb, 0.05 + 0.05 * np.sqrt(np.clip(1 - part, 0, 1)))


def round_rim(p, d, wide=0.1, high=0.05):
    p.high += high * np.sqrt(np.clip(1 - (1 - np.clip(d / wide, 0, 1)) ** 2, 0, 1))


def grass(kind, variant):
    def draw(p):
        top, d = air(kind, p.x, p.y)
        earth(p, variant, d)
        lawn(p, top, d)
        round_rim(p, d)
    return draw


def bricks_of(x, y, across, rows, gap, seed, shift=0.5):
    """How far inside of a stone each place is, and a number for each stone."""
    row = np.floor(y * rows)
    x = x * across + shift * (row % 2)
    column = np.floor(x)
    a, b = (x - column) / across, (y * rows - row) / rows
    d = np.minimum(np.minimum(a, 1 / across - a), np.minimum(b, 1 / rows - b)) - gap
    # Corners are round.
    r = 0.045
    dx, dy = np.minimum(a, 1 / across - a) - gap, np.minimum(b, 1 / rows - b) - gap
    bend = r - np.hypot(np.maximum(r - dx, 0), np.maximum(r - dy, 0))
    d = np.where((dx < r) & (dy < r), bend, d)
    own = np.random.default_rng(seed).random((rows, across))
    return d, own[row.astype(int) % rows, column.astype(int) % across], b * rows


def masonry(tones, across, rows, seed, moss=False, dim=1.0):
    def of(kind, variant):
        def draw(p):
            top, d = air(kind, p.x, p.y)
            p.fill(d, tones[2] * 0.75 * dim)
            inside, own, along = bricks_of(p.x, p.y, across, rows, 0.014, seed + variant)
            grain = cloudy(p.x, p.y, seed + 7)
            rgb = mix(tones[1], tones[0], 0.15 + own * 0.45 + (grain - 0.5) * 0.35)
            rgb = mix(rgb, tones[2], step(0.35, 0.0, own) * 0.4)
            rgb = mix(rgb, tones[0] * 1.1, step(0.06, 0.0, along - 0.10) * 0.45)
            rgb = mix(rgb, tones[2], step(0.72, 1.0, along) * 0.45)
            p.fill(np.minimum(inside, d), rgb * dim, 0.06 * np.sqrt(np.clip(inside / 0.05, 0, 1)) + grain * 0.015)
            p.shade(step(0.12, 0.0, d) * 0.5, tones[2] * 0.7 * dim)
            p.shade(step(0.045, 0.02, top) * step(0.0, 0.012, top) * 0.75, tones[0] * 1.18 * dim)
            if moss:
                wave = 0.07 + 0.09 * noise(p.x, p.y * 0, 5, 31)
                p.fill(np.minimum(wave - top, d), mix(GRASS[1], GRASS[2], step(0.3, 1.0, top / wave)), 0.08)
            round_rim(p, d)
        return draw
    return of


def slope(low, high):
    """Earth with grass on it, from one height to another."""
    def draw(p):
        surface = 1 - (low + (high - low) * p.x)
        top = p.y - surface
        lean = np.hypot(1, high - low)
        earth(p, 1 if high > 0.9 else 0, np.where(top < 9, top / lean, 0))
        # Its thin end goes over into the inner corner of the tile below.
        corner = np.sqrt(np.maximum(0.24**2 - np.where(high > low, p.x, 1 - p.x) ** 2, 0))
        lawn(p, top, top / lean, np.maximum(1 - surface, 0.0) + (corner if low == 0 else 0.0) + 0.02)
        round_rim(p, top / lean)
    return draw


# ------------------------------------------------------------ single things

def box(x, y, cx, cy, w, h, r):
    dx, dy = np.abs(x - cx) - w + r, np.abs(y - cy) - h + r
    return r - np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) - np.minimum(np.maximum(dx, dy), 0)


def line(x, y, a, b, wide, end=None):
    """A line that gets thinner."""
    (ax, ay), (bx, by) = a, b
    t = np.clip(((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2), 0, 1)
    end = wide if end is None else end
    return wide + (end - wide) * t - np.hypot(x - ax - (bx - ax) * t, y - ay - (by - ay) * t)


def brick(p):
    x, y = p.x, p.y
    tones = [color("e88a5a"), color("c4583a"), color("7d3028")]
    p.fill(box(x, y, 0.5, 0.5, 0.5, 0.5, 0.07), tones[2] * 0.75)
    inside, own, along = bricks_of(x, y, 2, 4, 0.016, 3)
    inside = np.minimum(inside, box(x, y, 0.5, 0.5, 0.485, 0.485, 0.06))
    rgb = mix(tones[1], tones[0], own * 0.45)
    rgb = mix(rgb, tones[0] * 1.08, step(0.3, 0.05, along) * 0.6)
    rgb = mix(rgb, tones[2], step(0.68, 1.0, along) * 0.5)
    p.fill(inside, rgb, 0.06 * np.sqrt(np.clip(inside / 0.05, 0, 1)))


def crate(p):
    x, y = p.x, p.y
    p.fill(box(x, y, 0.5, 0.5, 0.49, 0.49, 0.05), WOOD[2] * 0.8, 0.0)
    for i in range(4):
        cy = 0.2 + i * 0.2
        inside = box(x, y, 0.5, cy, 0.40, 0.092, 0.02)
        grain = noise(x * 0.5, y * 2 + i, 8, 20 + i)
        p.fill(inside, mix(WOOD[1], WOOD[0], 0.15 + grain * 0.5) * (0.92 - 0.05 * (i % 2)), 0.03)
    beams = [
        line(x, y, (0.16, 0.84), (0.84, 0.16), 0.065),
        box(x, y, 0.5, 0.085, 0.485, 0.08, 0.03), box(x, y, 0.5, 0.915, 0.485, 0.08, 0.03),
        box(x, y, 0.085, 0.5, 0.08, 0.485, 0.03), box(x, y, 0.915, 0.5, 0.08, 0.485, 0.03),
    ]
    for inside in beams:
        p.shade(step(-0.05, 0.0, inside) * 0.55, WOOD[2] * 0.6)
        light = step(0.07, 0.0, inside - 0.015)
        p.fill(inside, mix(mix(WOOD[1], WOOD[0], 0.6), WOOD[0] * 1.12, light * 0.7), 0.06 + 0.04 * np.sqrt(np.clip(inside / 0.05, 0, 1)))
    for cx in (0.085, 0.915):
        for cy in (0.085, 0.915):
            p.fill(0.026 - np.hypot(x - cx, y - cy), color("4c3b36"), 0.12)


def planks(kind, _):
    def draw(p):
        x, y = p.x, p.y
        ends = kind in (0, 1)
        if ends:
            body = box(x, y, 0.5, 0.15, 0.5, 0.15, 0.06)
        else:
            body = np.minimum(y, 0.30 - y)
        grain = noise(x, y * 2, 8, 41)
        rgb = mix(WOOD[1], WOOD[0], 0.25 + grain * 0.5)
        rgb = mix(rgb, WOOD[0] * 1.15, step(0.09, 0.02, y) * 0.8)
        rgb = mix(rgb, WOOD[2], step(0.17, 0.29, y) * 0.8)
        p.fill(body, rgb, 0.08 * np.sqrt(np.clip(body / 0.08, 0, 1)))
        seam = np.minimum(np.abs(x - 0.5), np.abs(x - np.round(x)) if not ends else 9)
        p.shade(step(0.014, 0.006, seam) * step(0.0, 0.02, body) * 0.8, WOOD[2] * 0.7)
        for cx in (0.10, 0.40, 0.60, 0.90):
            p.fill(0.018 - np.hypot(x - cx, y - 0.13), WOOD[2] * 0.7, 0.1)
        # What holds it up.
        for cx in (0.25, 0.75):
            leg = np.minimum(box(x, y, cx, 0.36, 0.045, 0.10, 0.02), y - 0.295)
            p.fill(leg, mix(WOOD[2], WOOD[1], step(0.45, 0.30, y) * 0.35), 0.03)
    return draw


def spikes(p):
    x, y = p.x, p.y
    for cx in (0.125, 0.375, 0.625, 0.875):
        half = np.clip((y - 0.36) / 0.64, 0, 1) * 0.12
        inside = np.minimum(half - np.abs(x - cx), y - 0.36)
        rgb = mix(color("eef3fb"), color("8d9ab0"), step(-0.03, 0.03, x - cx))
        rgb = mix(rgb, color("566078"), step(0.80, 1.05, y) * 0.8)
        p.fill(inside, rgb, 0.1 - np.abs(x - cx) * 0.8)


def water(frame, deep):
    def draw(p):
        x, y = p.x, p.y
        turn = 2 * np.pi * frame / 4
        rgb = mix(color("4fb4e8"), color("2f7fc4"), step(0.0, 1.0, y))
        if deep:
            rgb = np.broadcast_to(color("2f7fc4"), p.rgb.shape)
        surface = 0.16 + 0.035 * np.sin(2 * np.pi * x + turn) + 0.015 * np.sin(4 * np.pi * x - turn)
        d = np.full_like(x, 1.0) if deep else y - surface
        p.fill(d, rgb, 0.0)
        gleam = noise(x + 0.05 * np.sin(turn + y * 6.28), y * 2 + 0.1 * np.cos(turn), 4, 61)
        p.shade(step(0.72, 0.86, gleam) * (0.25 if deep else 0.4), color("a5e2fb"))
        if not deep:
            p.shade(step(0.07, 0.045, d) * 0.95, color("e8fbff"))
            p.shade(step(0.12, 0.06, d) * 0.4, color("a5e2fb"))
        p.alpha *= 0.82
    return draw


def tuft(blades):
    def draw(p):
        # In pixel art, nothing is thinner than a pixel.
        least = 0.55 / p.size
        for cx, lean, tall, tone in blades:
            inside = np.full_like(p.x, -9.0)
            for part in range(4):
                a, b = part / 4, (part + 1) / 4
                at = lambda t: (cx + lean * t * t, 1.02 - tall * t)
                inside = np.maximum(inside, line(p.x, p.y, at(a), at(b), np.maximum(0.035 * (1 - a) + 0.002, least), np.maximum(0.035 * (1 - b) + 0.002, least)))
            part = np.clip((1 - p.y) / tall, 0, 1)
            p.fill(inside, mix(GRASS[2], GRASS[tone], part), 0.03)
    return draw


TUFTS = [
    [(0.30, -0.16, 0.34, 1), (0.42, -0.05, 0.50, 0), (0.55, 0.06, 0.42, 1), (0.66, 0.17, 0.36, 0), (0.5, 0.18, 0.24, 1)],
    [(0.22, -0.12, 0.28, 0), (0.34, 0.04, 0.38, 1), (0.60, -0.08, 0.46, 0), (0.70, 0.08, 0.36, 1), (0.80, 0.14, 0.24, 0)],
]


def flower(petal, middle, lean):
    def draw(p):
        tuft([(0.36, -0.14, 0.22, 1), (0.62, 0.15, 0.26, 1)])(p)
        tuft([(0.5, lean, 0.52, 1)])(p)
        cx, cy = 0.5 + lean, 0.46
        angle = np.arctan2(p.y - cy, p.x - cx)
        far = np.hypot(p.x - cx, p.y - cy)
        edge = 0.115 + 0.045 * np.cos(angle * 5 + 0.6)
        p.fill(edge - far, mix(petal, petal * 0.72, step(0.02, 0.0, edge - far - 0.02) + (p.y - cy) * 1.5), 0.08)
        p.fill(0.048 - far, middle, 0.12)
    return draw


def mushroom(p):
    x, y = p.x, p.y
    stem = np.minimum(box(x, y, 0.5, 0.86, 0.085 + 0.04 * (y - 0.7), 0.20, 0.05), 1.01 - y)
    p.fill(stem, mix(color("fff3dc"), color("c9ab86"), step(0.44, 0.6, x)), 0.05)
    cap = np.minimum(1 - np.hypot((x - 0.5) / 0.27, (y - 0.70) / 0.29), (0.715 - y) * 4) * 0.27
    rgb = mix(color("f06a55"), color("a92f35"), step(-0.2, 0.24, (y - 0.55) + (x - 0.5) * 0.5))
    p.fill(cap, rgb, 0.16 * np.sqrt(np.clip(cap / 0.2, 0, 1)))
    for cx, cy, r in ((0.41, 0.56, 0.045), (0.56, 0.50, 0.035), (0.63, 0.64, 0.03), (0.50, 0.66, 0.022)):
        p.fill(np.minimum(r - np.hypot(x - cx, (y - cy) * 1.2), cap), color("fff3e2"), 0.17)


def bush(p):
    x, y = p.x, p.y
    balls = [(0.22, 0.80, 0.19), (0.78, 0.80, 0.19), (0.38, 0.62, 0.21), (0.63, 0.60, 0.22), (0.5, 0.82, 0.24)]
    for cx, cy, r in balls:
        far = np.hypot(x - cx, y - cy)
        rough = 0.018 * np.sin(np.arctan2(y - cy, x - cx) * 9 + cx * 20)
        d = np.minimum(r + rough - far, 1.01 - y)
        p.shade(step(-0.06, 0.0, d) * 0.35, GRASS[2] * 0.6)
        light = step(0.9, -0.9, ((y - cy) + (x - cx) * 0.45) / r)
        rgb = mix(GRASS[2], GRASS[1], light * 1.5)
        rgb = mix(rgb, GRASS[0], step(0.62, 0.95, light) * 0.8)
        rgb = mix(rgb, GRASS[0], step(0.72, 0.9, noise(x, y, 14, 71)) * 0.25)
        p.fill(d, rgb, 0.22 * np.sqrt(np.clip(d / r, 0, 1)))
    for cx, cy in ((0.30, 0.70), (0.66, 0.52), (0.58, 0.80), (0.80, 0.78), (0.44, 0.55)):
        p.fill(0.026 - np.hypot(x - cx, y - cy), color("e8505b"), 0.25)


def fence(p):
    x, y = p.x, p.y
    for cy in (0.55, 0.78):
        p.fill(0.045 - np.abs(y - cy), mix(WOOD[0], WOOD[1], step(-0.03, 0.045, y - cy)), 0.04)
    for cx in (0.25, 0.75):
        post = np.minimum(np.minimum(0.075 - np.abs(x - cx), 1.01 - y), y - 0.36 - np.abs(x - cx) * 0.9)
        p.shade(step(-0.04, 0.0, post) * 0.5, WOOD[2])
        p.fill(post, mix(WOOD[0] * 1.08, WOOD[1], step(-0.05, 0.06, x - cx)), 0.09)


def sign(p):
    x, y = p.x, p.y
    p.fill(np.minimum(0.05 - np.abs(x - 0.5), np.minimum(1.01 - y, y - 0.4)), mix(WOOD[1], WOOD[2], step(0.47, 0.55, x)), 0.04)
    board = np.minimum(box(x, y, 0.44, 0.42, 0.34, 0.17, 0.03), 9)
    tip = np.minimum(0.17 - np.abs(y - 0.42) - (x - 0.76) * 1.0, x - 0.70)
    board = np.maximum(board, np.minimum(tip, 0.17 - np.abs(y - 0.42)))
    p.fill(board, mix(WOOD[2], WOOD[1], 0.3), 0.06)
    p.fill(board - 0.025, mix(WOOD[0] * 1.05, WOOD[1], step(0.30, 0.62, y)), 0.09)
    arrow = np.maximum(line(x, y, (0.24, 0.42), (0.62, 0.42), 0.026), np.maximum(line(x, y, (0.52, 0.34), (0.64, 0.42), 0.026), line(x, y, (0.52, 0.50), (0.64, 0.42), 0.026)))
    p.fill(arrow, WOOD[2] * 0.85, 0.08)


def crystal(frame):
    def draw(p):
        x, y = p.x, p.y
        glow = 0.5 + 0.5 * np.cos(2 * np.pi * frame / 4)
        halo = np.clip(1 - np.hypot((x - 0.5) / 0.5, (y - 0.62) / 0.5), 0, 1) ** 2
        p.rgb = np.broadcast_to(color("63e6e2"), p.rgb.shape).copy()
        p.alpha = halo * (0.35 + 0.35 * glow)
        for cx, lean, tall, wide in ((0.30, -0.10, 0.42, 0.085), (0.70, 0.11, 0.46, 0.09), (0.5, 0.0, 0.74, 0.12)):
            t = np.clip((1.0 - y) / tall, 0, 1.2)
            mid = cx + lean * t
            half = wide * np.where(t < 0.65, 0.75 + t * 0.4, np.clip((1 - t) / 0.35, 0, 1) * 1.01)
            d = np.minimum(np.minimum(half - np.abs(x - mid), 1.01 - y), (1 - t) * tall)
            side = step(-0.004, 0.004, x - mid - 0.02)
            rgb = mix(color("d6fffa"), color("43c6d6"), side * 0.85 + (1 - t) * 0.25)
            rgb = mix(rgb, color("2b83ad"), step(0.25, 0.0, t) * 0.6)
            rgb = mix(rgb, color("ffffff"), np.full_like(x, 0.22 * glow))
            p.fill(d, rgb, 0.1 - np.abs(x - mid) * 0.5)
    return draw


def vine(p):
    x, y = p.x, p.y
    for cx, tall, seed in ((0.22, 0.86, 1), (0.52, 0.62, 2), (0.78, 0.96, 3)):
        sway = cx + 0.035 * np.sin(y * 9 + seed)
        p.fill(np.minimum(max(0.016, 0.5 / p.size) - np.abs(x - sway), tall - y), GRASS[2], 0.02)
        for i in range(int(tall / 0.13)):
            ly = 0.07 + i * 0.13
            side = 1 if (i + seed) % 2 else -1
            lx = cx + 0.035 * np.sin(ly * 9 + seed) + side * 0.055
            leaf = 1 - np.hypot((x - lx) / 0.062, (y - ly - side * (x - lx) * 0.5) / 0.036)
            p.fill(leaf * 0.036, mix(GRASS[1], GRASS[0], step(0.01, -0.03, y - ly) * 0.7), 0.05)


def rock(p):
    x, y = p.x, p.y
    for cx, cy, w, h in ((0.66, 0.90, 0.25, 0.22), (0.38, 0.84, 0.32, 0.34)):
        angle = np.arctan2((y - cy) / h, (x - cx) / w)
        edge = 1 - 0.05 * np.cos(angle * 5 + cx * 9)
        d = np.minimum((edge - np.hypot((x - cx) / w, (y - cy) / h)) * h, 1.01 - y)
        light = step(0.8, -0.9, (y - cy) / h + (x - cx) / w * 0.6)
        rgb = mix(STONE[2], STONE[1], light * 1.6)
        rgb = mix(rgb, STONE[0] * 1.08, step(0.55, 0.8, light))
        p.shade(step(-0.04, 0.0, d) * 0.4, STONE[2] * 0.6)
        p.fill(d, rgb, 0.2 * np.sqrt(np.clip(d / h, 0, 1)))


# ------------------------------------------------------------------ the sheet

stone = masonry(STONE, 2, 4, 101, moss=True)
wall = masonry(WALL, 2, 4, 131, dim=0.85)


def everything():
    cells = {}
    for kind in range(5):
        for variant in range(2):
            cells[kind, variant] = grass(kind, variant)
            cells[5 + kind, variant] = stone(kind, variant)
        cells[2 + kind, 2] = planks(kind, 0)
        cells[kind, 6] = wall(kind, 0)
    cells.update({
        (0, 2): brick, (1, 2): crate, (7, 2): spikes,
        (8, 2): slope(0, 1), (8, 3): slope(0, 0.5), (9, 3): slope(0.5, 1),
        (0, 4): tuft(TUFTS[0]), (0, 5): tuft(TUFTS[1]),
        (1, 4): flower(color("ff7fa8"), color("ffe07a"), 0.05),
        (1, 5): flower(color("8fb2ff"), color("fff1a8"), -0.05),
        (2, 4): mushroom, (3, 4): bush, (4, 4): fence, (5, 4): sign,
        (2, 5): rock, (3, 5): vine,
    })
    for frame in range(4):
        cells[frame, 3] = water(frame, False)
        cells[4 + frame, 3] = water(frame, True)
        cells[6 + frame, 4] = crystal(frame)
    return cells


TILESET = """(
    image: "tiles/meadow.png",
    tile: (128, 128),
    tiles: [
        (name: "grass", at: (0, 0), solid: Full, joins: Quarters, joins_with: ["slope", "slope low", "slope high"], variants: 2),
        (name: "stone", at: (5, 0), solid: Full, joins: Quarters, variants: 2),
        (name: "slope", at: (8, 2), solid: Slope(0.0, 1.0)),
        (name: "slope low", at: (8, 3), solid: Slope(0.0, 0.5)),
        (name: "slope high", at: (9, 3), solid: Slope(0.5, 1.0)),
        (name: "planks", at: (2, 2), solid: OneWay, joins: Quarters),
        (name: "brick", at: (0, 2), solid: Full),
        (name: "crate", at: (1, 2), solid: Full),
        (name: "spikes", at: (7, 2)),
        (name: "water", at: (0, 3), frames: 4, speed: 5.0),
        (name: "deep water", at: (4, 3), frames: 4, speed: 3.0),
        (name: "tuft", at: (0, 4), variants: 2),
        (name: "flower", at: (1, 4), variants: 2),
        (name: "mushroom", at: (2, 4)),
        (name: "bush", at: (3, 4)),
        (name: "fence", at: (4, 4)),
        (name: "sign", at: (5, 4)),
        (name: "rock", at: (2, 5)),
        (name: "vine", at: (3, 5)),
        (name: "crystal", at: (6, 4), frames: 4, speed: 4.0, glows: true),
        (name: "wall", at: (0, 6), joins: Quarters),
    ],
)
"""


def bytes_of(values):
    return (np.clip(values, 0, 1) * 255 + 0.5).astype(np.uint8)


def few_colors(sheet, count):
    """Pixel art has clear edges and few colors."""
    alpha = sheet[..., 3]
    solid = np.where(alpha > 0.5, 255, 0).astype(np.uint8)
    water = (alpha > 0.5) & (alpha < 0.9)
    rgb = Image.fromarray(bytes_of(sheet[..., :3]))
    seen = bytes_of(sheet[..., :3])[alpha > 0.5][None]
    palette = Image.fromarray(seen).quantize(count, Image.Quantize.MAXCOVERAGE, kmeans=4)
    rgb = np.array(rgb.quantize(palette=palette, dither=Image.Dither.NONE).convert("RGB"))
    rgb[solid == 0] = 0
    solid[water] = 210
    return Image.fromarray(np.dstack([rgb, solid]))


def sheets():
    # It uses what is above.
    import island

    return {
        "meadow": (everything, TILESET, (COLUMNS, ROWS)),
        "island": (island.everything, island.TILESET, (island.COLUMNS, island.ROWS)),
    }


def painted(sheet, key):
    """A tile in all three pictures."""
    result = []
    for size in (SIZE, NORMAL, PIXEL):
        p = Paint(size)
        sheets()[sheet][0]()[key](p)
        result.append(p.picture())
    (smooth, _), (_, ahead), (small, _) = result
    return key, smooth, ahead * 0.5 + 0.5, small


def write(name, workers, preview):
    cells, tileset, (columns, rows) = sheets()[name]
    smooth = np.zeros((rows * SIZE, columns * SIZE, 4))
    ahead = np.full((rows * NORMAL, columns * NORMAL, 3), (0.5, 0.5, 1.0))
    small = np.zeros((rows * PIXEL, columns * PIXEL, 4))
    keys = list(cells())
    for (column, row), *pictures in workers.map(painted, [name] * len(keys), keys):
        for sheet, size, what in zip((smooth, ahead, small), (SIZE, NORMAL, PIXEL), pictures):
            sheet[row * size : (row + 1) * size, column * size : (column + 1) * size] = what
    picture = Image.fromarray(bytes_of(smooth))
    picture.save(OUT / f"{name}.png", optimize=True)
    Image.fromarray(bytes_of(ahead)).save(OUT / f"{name}_normal.png", optimize=True)
    pixels = few_colors(small, 40)
    pixels.save(OUT / f"{name}_pixel.png", optimize=True)
    (OUT / f"{name}.tileset.ron").write_text(tileset, encoding="utf8", newline="\n")
    if preview:
        for look, image in ((name, picture), (f"{name}_pixel", pixels.resize(picture.size, Image.Resampling.NEAREST))):
            back = Image.new("RGBA", picture.size, (150, 200, 240, 255))
            back.alpha_composite(image)
            back.convert("RGB").save(preview / f"{look}.png")


def haze():
    """The air at the horizon, which gets thicker down there."""
    down = np.linspace(0, 1, 128)
    picture = np.zeros((128, 4, 4), np.uint8)
    picture[..., :3] = (236, 246, 252)
    picture[..., 3] = (down * down * (3 - 2 * down) * 0.8 * 255).astype(np.uint8)[:, None]
    Image.fromarray(picture).save(OUT / "haze.png", optimize=True)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    preview = Path(sys.argv[1]) if len(sys.argv) > 1 else None
    if preview:
        preview.mkdir(parents=True, exist_ok=True)
    with ProcessPoolExecutor(8) as workers:
        haze()
        for name in sheets():
            write(name, workers, preview)
    for file in sorted(OUT.iterdir()):
        print(file.name, file.stat().st_size // 1024, "KB")


if __name__ == "__main__":
    main()
