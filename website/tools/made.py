"""Draws two pictures of the front page anew: the things of the Platformer, half
smooth and half in pixel art, and the letters of Glyph Mine below the models they
were made from.
    python website/tools/made.py [<photos>]
<photos> is what `cargo run -p real_demos --example letter_pictures -- <photos>`
wrote. Without it only the first picture is made. Afterwards, run small.py."""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).resolve().parent.parent.parent
things = root / "crates/real_demos/src/platformer/pictures"
art = root / "games/glyph_mine/art"
images = root / "website/img"
SIZE = (1600, 900)
KEYS = "0123456789abcdefghijklmnopqrstuvwxyz"


def halves(name, scale):
    """Smooth on the left and pixels on the right, `scale` times as large."""
    smooth = Image.open(things / f"{name}.jpg").convert("RGB")
    smooth.putalpha(Image.open(things / f"{name}_alpha.png").convert("L"))
    pixels = Image.open(things / f"{name}_pixel.png").convert("RGBA")
    size = tuple(round(side * scale) for side in smooth.size)
    smooth = smooth.convert("RGBa").resize(size, Image.LANCZOS).convert("RGBA")
    pixels = pixels.resize(size, Image.NEAREST)
    half = size[0] // 2
    smooth.paste(pixels.crop((half, 0, *size)), (half, 0))
    return smooth


def pictures():
    whole = Image.new("RGBA", SIZE, "#8ccff2")
    ground = 800
    # Name, where its middle is, how large, how far in front.
    for name, x, scale, front in [("hut", 260, 0.86, 0), ("tree", 810, 0.82, 0), ("palm", 1370, 0.94, 0),
                                  ("chest", 590, 2.0, 55), ("crab", 1105, 2.2, 55)]:
        one = halves(name, scale)
        whole.alpha_composite(one, (round(x - one.width / 2), ground + front - one.height))
    whole.convert("RGB").save(images / "models-to-pictures.webp", quality=88, method=6)


def letters(name, index=0):
    """Rows of letters with their colors, from the art of the game."""
    palette, found = [], []
    for line in (art / f"{name}.txt").read_text(encoding="utf8").splitlines():
        if line.startswith("palette"):
            palette = line.split()[1:]
        elif line.startswith("picture"):
            found.append([])
        else:
            half = (len(line) - 3) // 2
            found[-1].append((line[1:1 + half], line[2 + half:2 + 2 * half]))
    return palette, found[index]


def models(photos):
    whole = Image.new("RGBA", SIZE, "#10142c")
    draw = ImageDraw.Draw(whole)
    face = ImageFont.truetype(str(root / "website/tools/fonts/Hack-Regular.ttf"), 42)
    wide, high = face.getlength("0"), 45
    for name, x, index in [("hero_side", 270, 3), ("crab", 800, 0), ("crate", 1330, 0)]:
        path = next(photos.glob(f"{name}.*.png"))
        columns, rows = map(int, path.stem.split(".")[1].split("x"))
        photo = Image.open(path).convert("RGBA")
        wide_one, high_one = photo.width // columns, photo.height // rows
        left = index * wide_one
        photo = photo.crop((left, 0, left + wide_one, high_one))
        photo = photo.crop(photo.getbbox())
        scale = min(360 / photo.width, 340 / photo.height)
        photo = photo.resize((round(photo.width * scale), round(photo.height * scale)), Image.LANCZOS)
        whole.alpha_composite(photo, (round(x - photo.width / 2), 410 - photo.height))
        palette, lines = letters(name, index)
        lines = [line for line in lines if line[0].strip()]
        top = 850 - len(lines) * high
        for row, (line, keys) in enumerate(lines):
            for column, (letter, key) in enumerate(zip(line, keys)):
                if letter != " " and key != " ":
                    at = (x + (column - len(line) / 2) * wide, top + row * high)
                    draw.text(at, letter, font=face, fill=palette[KEYS.index(key)])
    whole.convert("RGB").save(images / "models-to-letters.webp", quality=88, method=6)


pictures()
if sys.argv[1:]:
    models(Path(sys.argv[1]))
