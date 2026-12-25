"""Turns pictures into letters, for everything in Glyph Mine that is not written by hand.

    cargo run -p real_demos --example letter_pictures -- <photos>
    python games/tools/glyph_mine/sheet.py <photos> [folder]

puts all of them onto one picture, where every letter covers 12 by 24 pixels, picks
a letter for each such place by how light it is there, and writes them to
games/glyph_mine/art/*.txt with a color for each letter. With a folder, that picture
is saved there to look at. The game itself is made from these files alone, see build.py.
"""

import math
import random
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ART = Path(__file__).resolve().parents[2] / "glyph_mine" / "art"
CELL = (12, 24)
COLUMNS = 160
FONT = ART.parents[1] / "coin_rush" / "fonts" / "title.ttf"


# ---------------------------------------------------------------- pictures

def photo(folder, name):
    """The pictures of a model, from left to right."""
    path = next(folder.glob(f"{name}.*.png"))
    columns, rows = map(int, path.stem.split(".")[1].split("x"))
    image = Image.open(path).convert("RGBA")
    width, height = image.width // columns, image.height // rows
    corners = [(x * width, y * height) for y in range(rows) for x in range(columns)]
    return [image.crop((x, y, x + width, y + height)) for x, y in corners]


def rocked(image, degrees, squash):
    """A step of something that has no animation of its own."""
    turned = image.rotate(degrees, Image.BICUBIC, expand=False)
    small = turned.resize((image.width, round(image.height * squash)), Image.LANCZOS)
    out = Image.new("RGBA", image.size)
    out.alpha_composite(small, (0, image.height - small.height))
    return out


def open_chest(image):
    width, height = image.size
    lid, box = image.crop((0, 0, width, int(height * 0.42))), image.crop((0, int(height * 0.5), width, height))
    out = Image.new("RGBA", image.size)
    draw = ImageDraw.Draw(out)
    draw.rectangle((width * 0.06, height * 0.2, width * 0.94, height * 0.6), fill=(40, 22, 12, 255))
    for x, y, size in ((0.3, 0.42, 0.13), (0.52, 0.36, 0.16), (0.72, 0.43, 0.12)):
        spot = (width * (x - size), height * (y - size), width * (x + size), height * (y + size))
        draw.ellipse(spot, fill=(255, 214, 92, 255))
    out.alpha_composite(lid.resize((width, int(height * 0.24)), Image.LANCZOS), (0, 0))
    out.alpha_composite(box, (0, height - box.height))
    return out


def open_door(image):
    """Light behind the arch instead of the red door."""
    width, height = image.size
    out = image.copy()
    draw = ImageDraw.Draw(out)
    left, right, top = width * 0.225, width * 0.785, height * 0.25
    round_part = right - left
    steps = 24
    for step in range(steps):
        part = step / steps
        inset = part * round_part * 0.36
        color = tuple(int(a + (b - a) * part) for a, b in zip((70, 190, 150), (235, 255, 240))) + (255,)
        area = (left + inset, top + inset, right - inset, top + round_part - inset)
        draw.ellipse(area, fill=color)
        draw.rectangle((left + inset, top + round_part / 2, right - inset, height * 0.97), fill=color)
    return out


def ghost(step, steps):
    """There is no model of a shade, so it is drawn."""
    width, height = 336, 432
    phase = step / steps * math.tau
    image = Image.new("RGBA", (width, height))
    draw = ImageDraw.Draw(image)
    hem = [(x, height * 0.84 + math.sin(x / width * math.tau * 2.0 + phase) * 30) for x in range(24, width - 23, 6)]
    side = [(24 + math.sin(phase + 1) * 8, height * 0.55), (width - 24 + math.sin(phase) * 8, height * 0.55)]
    dome = [(width / 2 + math.cos(a) * 132, height * 0.4 - math.sin(a) * 160) for a in np.linspace(0, math.pi, 40)]
    draw.polygon([side[1], *dome, side[0], *hem], fill=(120, 96, 190, 255))
    shine = Image.new("RGBA", image.size)
    ImageDraw.Draw(shine).ellipse((70, 40, 200, 230), fill=(190, 170, 255, 235))
    image = Image.composite(Image.alpha_composite(image, shine.filter(ImageFilter.GaussianBlur(24))), image, image.getchannel("A"))
    draw = ImageDraw.Draw(image)
    for x in (112, 224):
        draw.ellipse((x - 34, 140, x + 34, 218), fill=(18, 6, 26, 255))
        draw.ellipse((x - 17, 164, x + 17, 206), fill=(255, 60, 70, 255))
    draw.ellipse((144, 250, 192, 300), fill=(18, 6, 26, 255))
    return image


# The faces of a cut gem, seen from the front.
FACES = [
    ([(6, 26), (20, 10), (22, 26)], 0.74), ([(20, 10), (44, 10), (32, 26)], 0.95), ([(20, 10), (32, 26), (22, 26)], 0.6),
    ([(44, 10), (42, 26), (32, 26)], 0.6), ([(44, 10), (58, 26), (42, 26)], 0.45), ([(6, 26), (22, 26), (32, 58)], 0.6),
    ([(22, 26), (32, 26), (32, 58)], 0.76), ([(32, 26), (42, 26), (32, 58)], 0.45), ([(42, 26), (58, 26), (32, 58)], 0.32),
]


def gem(step, steps):
    """A light wanders over its faces."""
    image = Image.new("RGBA", (384, 384))
    draw = ImageDraw.Draw(image)
    for index, (points, light) in enumerate(FACES):
        middle = sum(x for x, _ in points) / 3 / 64
        glint = max(0, 1 - abs(middle - (step + 0.5) / steps) * 4.5) if step else 0
        light = min(1, light + glint * 0.45)
        value = int(255 * light)
        draw.polygon([((x - 4) * 6.8, (y - 8) * 7.4) for x, y in points], fill=(value, value, value, 255))
    return image


def words(text, size):
    """The title, with light from above and a dark lower edge."""
    font = ImageFont.truetype(str(FONT), 300)
    left, top, right, bottom = font.getbbox(text)
    mask = Image.new("L", (right - left, bottom - top))
    ImageDraw.Draw(mask).text((-left, -top), text, font=font, fill=255)
    mask = mask.resize((size[0] * CELL[0], size[1] * CELL[1]), Image.LANCZOS)
    height, width = mask.height, mask.width
    down = np.linspace(0, 1, height)[:, None, None]
    across = np.linspace(0, 1, width)[None, :, None]
    colors = np.array([255, 226, 120]) * (1 - down) + np.array([226, 84, 22]) * down
    colors = colors * (0.9 + 0.1 * np.sin(across * 9))
    image = Image.fromarray(np.broadcast_to(colors, (height, width, 3)).astype(np.uint8)).convert("RGBA")
    image.putalpha(mask)
    return image


def rock(size):
    """The top of the rock between the tunnels. Its left edge fits its right."""
    chance = random.Random(7)
    width, height = size[0] * 4, size[1] * 8
    spots = [(chance.random() * width, chance.random() * height, chance.uniform(0.25, 0.9)) for _ in range(34)]
    y, x = np.mgrid[0:height, 0:width].astype(float)
    far, near, light = np.full((height, width), 1e9), np.full((height, width), 1e9), np.zeros((height, width))
    for sx, sy, bright in spots:
        dx = np.abs(x - sx)
        dy = np.abs(y - sy)
        way = np.hypot(np.minimum(dx, width - dx), np.minimum(dy, height - dy))
        closer = way < near
        far = np.where(closer, near, np.minimum(far, way))
        light = np.where(closer, bright, light)
        near = np.where(closer, way, near)
    edge = np.clip((far - near) / 5, 0, 1)
    value = light * edge * (1.05 - y / height * 0.1)
    rgb = np.stack([value * 150, value * 158, value * 196, np.full_like(value, 255)], -1)
    image = Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8))
    return image.resize((size[0] * CELL[0], size[1] * CELL[1]), Image.LANCZOS)


# ------------------------------------------------------------------ layout

RUN = [0, 2, 3, 4, 5, 6, 7]


def figures(folder):
    """Name, columns and rows of a picture, the pictures, and how they fit."""
    crab, chest, door = photo(folder, "crab")[0], photo(folder, "chest")[0], photo(folder, "door")[0]
    ball = photo(folder, "ball")[0]
    side = max(ball.size)
    whole = Image.new("RGBA", (side, side))
    whole.alpha_composite(ball, ((side - ball.width) // 2, (side - ball.height) // 2))
    ball = [whole.rotate(-step * 45 / 2, Image.BICUBIC) for step in range(4)]
    pick = lambda name, numbers: [photo(folder, name)[number] for number in numbers]
    steps = [(0, 1), (4, 0.93), (0, 1), (-4, 0.93)]
    return [
        ("hero_front", (14, 9), pick("hero_front", RUN)),
        ("hero_cheer", (14, 9), pick("hero_cheer", [0, 3, 4, 5])),
        ("hero_back", (14, 9), pick("hero_back", RUN)),
        ("shade", (14, 9), [ghost(step, 4) for step in range(4)]),
        ("hero_side", (14, 9), pick("hero_side", RUN)),
        ("crab", (14, 6), [rocked(crab, *step) for step in steps]),
        ("ball", (14, 7), ball),
        ("chest", (14, 6), [chest, open_chest(chest)]),
        ("crate", (10, 6), photo(folder, "crate")),
        ("gem", (8, 4), [gem(step, 4) for step in range(4)]),
        ("door", (18, 9), [door, open_door(door)]),
        ("ruin", (14, 10), photo(folder, "ruin")),
        ("brazier", (12, 8), photo(folder, "brazier")),
        ("torch", (8, 5), photo(folder, "torch")),
        ("spikes", (16, 4), photo(folder, "spikes")),
        ("drum", (10, 7), photo(folder, "drum")),
        ("wall", (76, 8), photo(folder, "wall")),
        ("rock", (76, 8), [rock((76, 8))]),
        ("title", (110, 9), [words("GLYPH MINE", (110, 9))]),
    ]


STRETCHED = {"wall", "rock", "title"}


def layout(all_figures):
    """Where the pictures are on the sheet, in letters."""
    left = top = high = 0
    places = []
    for name, (columns, rows), pictures in all_figures:
        for index, image in enumerate(pictures):
            if left + columns > COLUMNS:
                left, top, high = 0, top + high, 0
            places.append((name, index, (left, top, columns, rows), image))
            left, high = left + columns, max(high, rows)
    return places, top + high


def fitted(name, image, size):
    """The picture in the middle of its place, standing on its lower edge."""
    width, height = size[0] * CELL[0], size[1] * CELL[1]
    if name in STRETCHED:
        return image.resize((width, height), Image.LANCZOS)
    scale = min(width / image.width, height / image.height)
    small = image.resize((round(image.width * scale), round(image.height * scale)), Image.LANCZOS)
    out = Image.new("RGBA", (width, height))
    out.alpha_composite(small, ((width - small.width) // 2, height - small.height))
    return out


def sheets(folder):
    """The sheet in its colors, and the places on it."""
    places, rows = layout(figures(folder))
    sheet = Image.new("RGBA", (COLUMNS * CELL[0], rows * CELL[1]))
    for name, _, (left, top, *size), image in places:
        sheet.alpha_composite(fitted(name, image, size), (left * CELL[0], top * CELL[1]))
    return sheet, places


def shown(sheet):
    """How light each pixel should look."""
    pixels = np.asarray(sheet).astype(float) / 255
    solid = pixels[..., 3] > 0.5
    light = pixels[..., :3] @ np.array([0.35, 0.45, 0.2])
    # Dark clothes would become dots. Color says that they are dark, and the
    # letters only have to show the shape.
    return np.where(solid, 0.16 + 0.84 * np.clip(light, 0, 1) ** 0.62, 0)


# ----------------------------------------------------------------- letters

KEYS = "0123456789abcdefghijklmnopqrstuvwxyz"
MOST_COLORS = 14
# From letters that cover little of their place to those that cover much.
LETTERS = " .,:;clodxkO0KXNW"


def written(sheet):
    """A line of letters for each row of places on the sheet."""
    light = shown(sheet)
    rows, columns = light.shape[0] // CELL[1], light.shape[1] // CELL[0]
    places = light.reshape(rows, CELL[1], columns, CELL[0]).mean((1, 3))
    steps = np.clip(places * len(LETTERS), 0, len(LETTERS) - 1).astype(int)
    return ["".join(LETTERS[step] for step in row) for row in steps]


def strong(color):
    """Letters cover only a part of their place, so their colors are lighter and
    fuller than those of the picture."""
    color = np.asarray(color, float) / 255
    middle = color.mean(-1, keepdims=True)
    color = np.clip(middle + (color - middle) * 1.3, 0, 1)
    top = color.max(-1, keepdims=True)
    return np.clip(color / np.maximum(top, 1e-3) * (0.34 + 0.66 * top ** 0.8), 0, 1) * 255


def write(folder, target):
    sheet, places = sheets(folder)
    if target:
        target.mkdir(parents=True, exist_ok=True)
        sheet.save(target / "sheet.png")
    lines = written(sheet)
    pixels = np.asarray(sheet).astype(float)
    found = {}
    for name, index, (left, top, columns, rows), _ in places:
        letters, colors = [], []
        for row in range(top, top + rows):
            line = lines[row]
            for column in range(left, left + columns):
                area = pixels[row * CELL[1]:(row + 1) * CELL[1], column * CELL[0]:(column + 1) * CELL[0]]
                solid = area[..., 3] > 128
                letter = line[column]
                share = solid.mean()
                # What is far around a shape is noise, and a hole in it is dark.
                letter = " " if share < 0.3 else "." if letter == " " else letter
                letters.append(letter)
                colors.append(area[solid][:, :3].mean(0) if letter != " " else None)
        found.setdefault(name, []).append((index, columns, letters, colors))
    for name, pictures in found.items():
        used = [color for _, _, _, colors in pictures for color in colors if color is not None]
        used = strong(np.array(used))
        row = Image.fromarray(used.round().astype(np.uint8)[None])
        small = row.quantize(min(MOST_COLORS, len(used)), Image.MEDIANCUT, kmeans=4)
        palette = np.array(small.getpalette()[: MOST_COLORS * 3]).reshape(-1, 3)
        keys = iter(np.asarray(small)[0])
        text = ["palette " + " ".join("#%02x%02x%02x" % tuple(color) for color in palette)]
        for index, columns, letters, colors in pictures:
            text.append(f"picture {index}")
            marks = [" " if color is None else KEYS[next(keys)] for color in colors]
            for start in range(0, len(letters), columns):
                text.append("|" + "".join(letters[start : start + columns]) + "|" + "".join(marks[start : start + columns]) + "|")
        (ART / f"{name}.txt").write_text("\n".join(text) + "\n", encoding="utf8", newline="\n")
    print(", ".join(found))


if __name__ == "__main__":
    photos, *more = map(Path, sys.argv[1:])
    write(photos, more[0] if more else None)
