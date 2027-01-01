"""Makes the pictures of the platformer from 3D models:

    python crates/real_demos/tools/platformer_pictures.py [name]...

Every picture gets a normal map for the lights of the game, and a version in
pixel art with 16 pixels to the meter. Needs Pillow and NumPy. The programs that
photograph the models are built first.

A picture is kept as a JPEG for its colors and a PNG for what is see-through,
which together are much smaller than one PNG.
"""

import os
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "crates/real_demos/src/platformer/pictures"
# Written by the engine from a few numbers, see `things`.
MODELS = ROOT / "target/things"
PAINTINGS = ROOT / "crates/real_demos/paintings"
RUSH = ROOT / "games/coin_rush/models"
PROGRAMS = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release/examples"

# Pixels in one meter.
FINE, COARSE = 96, 16

# Things that stand still: the model, how it is turned, and its height in meters.
# Some are painted in another color, or cut off at the bottom. Things without a
# model are put together by bake_scenery.
THINGS = {
    "hut": (None, 0, 5.0),
    "palm": (None, 0, 5.4),
    "palm_back": (None, 0, 4.6),
    "tree": (None, 0, 6.6, (1, 1, 1), 0.022),
    "ruin": (MODELS / "ruin.glb", 180, 3.9, (1, 1, 1), 0.016),
    "ruin_back": (MODELS / "ruin.glb", 325, 3.0, (1, 1, 1), 0.016),
    "leafy": (None, 0, 4.8, (1, 1, 1), 0.022),
    "pine": (None, 0, 5.3),
    "rock": (RUSH / "rock.glb", 0, 0.9),
    "bush": (None, 0, 1.15),
    "barrel": (MODELS / "barrel.glb", 180, 0.95),
    "chest": (MODELS / "chest.glb", 200, 0.75),
    "brazier": (MODELS / "brazier.glb", 180, 1.0),
    "crate": (MODELS / "crate.glb", 180, 0.96),
    "spikes": (MODELS / "spikes.glb", 180, 0.53),
    "crab": (MODELS / "crab.glb", 180, 0.85),
    "raft": (MODELS / "raft.glb", 180, 0.57),
}

# Trees whose models stand on a small light plate, which is taken away.
ON_PLATES = {"tree", "leafy"}

# Things in several pictures: the model, how it is turned, pixels of one picture,
# what is on them, and its height in meters.
SHEETS = {
    "hero": (RUSH / "hero.glb", -62, 176, "Idle:4 Run:8 Jump:1@0.35 Jump:1@0.6 Cheer:4", 1.375),
    "coin": (RUSH / "coin.glb", 0, 96, "turn:8", 0.75),
}

# Baked by programs of their own, already with the right number of pixels.
SCENES = {"bake_level": "ground", "bake_backdrop": "far"}


def run(program, *arguments):
    done = subprocess.run([PROGRAMS / program, *map(str, arguments)], capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"{program} {arguments}\n{done.stdout}\n{done.stderr}")
    return done.stdout


def spread(picture):
    """Lets colors run out into what is see-through, where a JPEG would blend them
    with black."""
    picture = picture.convert("RGBA")
    result = np.asarray(picture).astype(float)
    alpha = result[..., 3:] / 255
    colors, weight = result[..., :3] * alpha, alpha.copy()
    total, sure = colors.copy(), weight.copy()
    for width in (2, 4, 8, 16, 32):
        blur = ImageFilter.BoxBlur(width)
        parts = [np.asarray(Image.fromarray(np.uint8(p)).filter(blur)).astype(float)
                 for p in (np.clip(colors[..., 0], 0, 255), np.clip(colors[..., 1], 0, 255),
                           np.clip(colors[..., 2], 0, 255), weight[..., 0] * 255)]
        share = 1e-3 * 0.1 ** (width / 8)
        total += np.stack(parts[:3], -1) * share
        sure += parts[3][..., None] / 255 * share
    shown = np.where(sure > 1e-9, total / np.maximum(sure, 1e-9), 128)
    return Image.fromarray(np.uint8(np.clip(shown, 0, 255)))


def pixels(picture, size, colors=28, line=True, brighter=0.0):
    """A version of the picture in pixel art, with a dark line around it. The
    engine's editor makes it the same way for sprites."""
    with tempfile.TemporaryDirectory() as folder:
        before, after = Path(folder) / "before.png", Path(folder) / "after.png"
        picture.convert("RGBA").save(before)
        plain = [] if line else ["plain"]
        run("pixels", before, after, f"{size[0]}x{size[1]}", colors, *plain, f"{brighter:.2f}")
        return Image.open(after).convert("RGBA")


def save(name, picture, normals=None, small=None, quality=88):
    OUT.mkdir(parents=True, exist_ok=True)
    spread(picture).save(OUT / f"{name}.jpg", quality=quality, optimize=True)
    alpha = picture.getchannel("A")
    alpha.point(lambda a: 0 if a < 6 else a // 8 * 8 + a // 32).save(OUT / f"{name}_alpha.png", optimize=True)
    if normals:
        normals.convert("RGB").save(OUT / f"{name}_normal.jpg", quality=80, optimize=True)
    if small:
        small = small.quantize(80, method=Image.FASTOCTREE, dither=0)
        small.save(OUT / f"{name}_pixel.png", optimize=True)
    size = sum(file.stat().st_size for file in OUT.glob(f"{name}*") if file.stem.split("_alpha")[0].split("_normal")[0].split("_pixel")[0] == name)
    print(f"{name}: {picture.width} x {picture.height}, {size // 1024} KB")


def without_plate(picture):
    """Takes away what is light and gray at the foot of a tree."""
    data = np.array(picture)
    rows = np.flatnonzero(data[..., 3].max(1) > 24)
    foot = rows[-1] - (rows[-1] - rows[0]) // 21
    colors = data[foot:, :, :3].astype(int)
    light = (colors.max(-1) > 135) & (np.ptp(colors, -1) < 26)
    # Its rim is mixed with other colors.
    grown = Image.fromarray(np.uint8(light) * 255).filter(ImageFilter.MedianFilter(3)).filter(ImageFilter.MaxFilter(5))
    data[foot:, :, 3][np.asarray(grown) > 0] = 0
    return Image.fromarray(data)


def mended(name, small):
    """Small repairs by hand, where a few pixels have to show much: no gaps in
    the edges of crates and spikes, whole legs for the brazier, and eyes for the crab."""
    dots = small.load()
    if name in ("crate", "spikes"):
        for x in range(small.width):
            rows = [y for y in range(small.height) if dots[x, y][3]]
            for y in range(rows[0], rows[-1]) if rows else ():
                if not dots[x, y][3]:
                    dots[x, y] = dots[x, y - 1]
    if name == "brazier":
        # Between the bowl and the stones: how far the legs are from the middle one.
        for y, far in zip(range(7, 13), (3, 3, 2, 2, 2, 3)):
            for x in range(small.width):
                leg = x == 6 or abs(x - 6) == far
                color = ((92, 58, 40), (70, 52, 42), (46, 32, 27))[(x > 5) + (x > 6)]
                dots[x, y] = (*color, 255) if leg or (y == 10 and abs(x - 6) < far) else (0, 0, 0, 0)
    if name == "crab":
        for x in range(small.width):
            top = next((y for y in range(small.height) if dots[x, y][3]), small.height)
            # The only gray things at the top are its eyes.
            if top < small.height // 2 and max(dots[x, top][:3]) - min(dots[x, top][:3]) < 40:
                dots[x, top] = (250, 246, 238, 255)
                dots[x, top + 1] = (26, 18, 30, 255)
    return small


def thing(name, folder):
    model, turn, height, paint, cut = (*THINGS[name], (1, 1, 1), 0)[:5]
    file = Path(folder) / f"{name}.png"
    if model:
        run("sprite_sheet", model, file, 1024, turn, "still")
    else:
        run("bake_scenery", folder, name)
    big, bumps = Image.open(file).convert("RGBA"), Image.open(file.with_name(f"{name}_normal.png"))
    if name in ON_PLATES:
        big = without_plate(big)
    solid = big.getchannel("A").point(lambda a: 255 * (a > 24))
    if paint != (1, 1, 1):
        data = np.asarray(big) / 255
        big = Image.fromarray(np.uint8(data * (*paint, 1) * 255))
    left, top, right, bottom = solid.getbbox()
    height, bottom = height * (1 - cut), round(bottom - (bottom - top) * cut)
    # A whole number of coarse pixels, so that both versions cover the same.
    meters = height / (bottom - top)
    size = [max(2, round((right - left) * meters * COARSE)), max(2, round(height * COARSE))]
    fine = tuple(side * FINE // COARSE for side in size)
    area = (left, top, right, bottom)
    picture = big.convert("RGBa").resize(fine, Image.LANCZOS, area).convert("RGBA")
    bumps = bumps.convert("RGB").resize((fine[0] // 2, fine[1] // 2), Image.LANCZOS, tuple(side / 2 for side in area))
    save(name, picture, bumps, mended(name, pixels(big.crop(area), tuple(size))))


def sheet(name, folder):
    model, turn, size, shown, height = SHEETS[name]
    file = Path(folder) / f"{name}.png"
    run("sprite_sheet", model, file, size, turn, *shown.split())
    picture = Image.open(file)
    count = picture.width // size
    small = pixels(picture, (round(height * COARSE) * count, round(height * COARSE)), 40, True, 0.07)
    save(name, picture, Image.open(file.with_name(f"{name}_normal.png")), small)


def cut_white(picture):
    """What a painting shows on white."""
    data = np.asarray(picture.convert("RGB")).astype(float) / 255
    alpha = np.clip((1 - data.min(-1)) * 5, 0, 1)
    rgb = np.clip((data - (1 - alpha[..., None])) / np.maximum(alpha[..., None], 1e-3), 0, 1)
    return Image.fromarray(np.uint8(np.dstack([rgb, alpha]) * 255))


def paintings():
    """Leaves close to the camera, which are dark and out of focus, and mountains."""
    for name, box, height, dark in [("canopy", (0, 0, 1536, 500), 3.6, 0.8), ("fern", (100, 30, 920, 640), 2.6, 0.75)]:
        picture = cut_white(Image.open(PAINTINGS / f"{name}.png").crop(box))
        size = (round(picture.width / picture.height * height * COARSE), round(height * COARSE))
        fine = tuple(side * 64 // COARSE for side in size)
        picture = picture.convert("RGBa").resize(fine, Image.LANCZOS).filter(ImageFilter.GaussianBlur(1.6)).convert("RGBA")
        data = np.asarray(picture).astype(float)
        gray = data[..., :3].mean(-1, keepdims=True)
        tint = np.array([0.55, 0.95, 0.85])
        # They end softly on both sides.
        ends = np.minimum(np.arange(picture.width), np.arange(picture.width)[::-1]) / 150
        if name == "canopy":
            data[..., 3] *= np.clip(ends, 0, 1)[None, :] ** 1.5
        data[..., :3] = (gray * 0.45 + data[..., :3] * 0.55) * tint * dark
        picture = Image.fromarray(np.uint8(np.clip(data, 0, 255)))
        save(name, picture, None, pixels(picture, size, 10), 82)
    picture = Image.open(PAINTINGS / "mountains.png").convert("RGB")
    # Snow is white as well, so the sky ends in every column where something
    # else than white begins.
    data = np.asarray(picture).astype(int).min(-1) < 244
    first = np.where(data.any(0), data.argmax(0), 0)
    # Snow right below the sky would leave upright cuts. No side of a mountain
    # is steeper than this.
    columns = np.arange(picture.width)
    first = (first[None, :] + 1.1 * np.abs(columns[:, None] - columns[None, :])).min(1)
    sky = np.arange(picture.height)[:, None] < first[None, :]
    alpha = Image.fromarray(np.uint8(~sky) * 255).filter(ImageFilter.MedianFilter(5)).filter(ImageFilter.GaussianBlur(0.8))
    picture = picture.convert("RGBA")
    picture.putalpha(alpha)
    # The left end once more, blended into the right one, so that it repeats.
    wide, blend = picture.width - 160, 160
    data = np.asarray(picture.convert("RGBa")).astype(float)
    share = np.linspace(0, 1, blend)[None, :, None]
    data[:, :blend] = data[:, wide:] * (1 - share) + data[:, :blend] * share
    picture = Image.fromarray(np.uint8(data[:, :wide]), "RGBa").convert("RGBA").crop((0, 60, wide, 640))
    save("mountains", picture, None, pixels(picture, (wide // 4, 145), 18, False), 86)


def scenes(folder):
    for program, prefix in SCENES.items():
        run(program, folder)
    for file in sorted(Path(folder).glob("*.png")):
        if file.stem.endswith("_normal"):
            continue
        picture = Image.open(file)
        bumps = file.with_name(f"{file.stem}_normal.png")
        far = {"hills": 40, "meadow": 64, "flag": 192}.get(file.stem, FINE)
        size = tuple(round(side / far * COARSE) for side in picture.size)
        save(file.stem, picture, Image.open(bumps) if bumps.exists() else None, pixels(picture, size, 40, far >= FINE), 84)
    (OUT / "pieces.txt").write_text((Path(folder) / "pieces.txt").read_text(), newline="\n")


def main():
    names = sys.argv[1:]
    # The game holds all pictures, and the bakers are built with it, so files
    # of new things have to be there before.
    for name in THINGS:
        for ending in (".jpg", "_alpha.png", "_pixel.png", "_normal.jpg"):
            (OUT / (name + ending)).touch()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "real_demos", "--example", "sprite_sheet",
                    "--example", "bake_level", "--example", "bake_backdrop", "--example", "bake_scenery"], cwd=ROOT, check=True)
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "real_sprites", "--example", "pixels"], cwd=ROOT, check=True)
    subprocess.run(["cargo", "run", "-q", "--release", "-p", "real_props", "--example", "write", "--", MODELS], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory() as folder:
        for name in THINGS:
            if not names or name in names:
                thing(name, folder)
        for name in SHEETS:
            if not names or name in names:
                sheet(name, folder)
    if not names or "paintings" in names:
        paintings()
    if not names or "scenes" in names:
        with tempfile.TemporaryDirectory() as folder:
            scenes(folder)


if __name__ == "__main__":
    main()
