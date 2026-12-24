"""Takes the pictures of the front page anew and writes them into website/img.
    python website/tools/pictures.py [part ...]
The parts are the names in PARTS below. Needs Pillow. Afterwards, run small.py,
share.py and update.mjs."""
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image

root = Path(__file__).resolve().parent.parent.parent
images = root / "website/img"
release = root / "target/release"
LEVELS = ["meadow", "stepping-stones", "thin-ice", "night-watch", "volcano"]
# Where the inspector is in the picture of the editor, and the icons in theirs.
INSPECTOR = (1667, 268, 2160, 746)
ICONS = (334, 0, 2160, 1290)


def run(program, *arguments):
    subprocess.run([release / program, *arguments], cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def save(path, name, part=None, size=None, quality=86):
    picture = Image.open(path).convert("RGB")
    if part:
        picture = picture.crop(part)
    if size:
        picture = picture.resize(size, Image.LANCZOS)
    picture.save(images / f"{name}.webp", quality=quality, method=6)


def landscape(to):
    run("examples/shaders", "--shot", to, "2400x1200", "website")
    save(to / "website.png", "landscape")
    save(to / "website_low_poly.png", "landscape-low-poly")


def coin_rush(to):
    for style, name in (("stylized", "coin-rush"), ("low poly", "coin-rush-low-poly")):
        run("examples/coin_rush", "--tour", to / name, "1920x1200", style)
        save(to / name / "level-1-later.png", name, quality=84)


def levels(to):
    run("examples/coin_rush", "--cards", to)
    for number, name in enumerate(LEVELS, 1):
        save(to / f"level_{number}.png", f"level-{name}", size=(640, 360), quality=82)


def demos(to):
    run("examples/knockdown", "--shot", to / "knockdown", "1920x1080")
    save(to / "knockdown/explosion.png", "knockdown")
    run("examples/particles", "--shot", to / "particles", "1920x1080")
    save(to / "particles/overview.png", "particles")
    run("examples/roads", "--shot", to / "roads", "2720x1530")
    save(to / "roads/roads.png", "roads", (480, 494, 1760, 1214))


def platformer(to):
    for style, name in (("stylized", "platformer"), ("pixel art", "platformer-pixels")):
        run("examples/platformer", "--shot", to / name, "2000x1000", style)
        save(to / name / "start.png", name)


def editor(to):
    run("real_editor", "--shot", to, "website")
    save(to / "hub.png", "hub", quality=84)
    save(to / "editor.png", "editor", quality=84)
    save(to / "editor.png", "inspector", INSPECTOR)
    save(to / "icon-picker.png", "icon-picker", ICONS, quality=84)


def assistant(to):
    run("real_editor", "--shot", to, "assistant")
    save(to / "assistant.png", "assistant", quality=84)


def worlds(to):
    run("real_editor", "--shot", to, "worlds")
    save(to / "worlds.png", "worlds", quality=84)


PARTS = {part.__name__: part for part in (landscape, coin_rush, levels, demos, platformer, editor, assistant, worlds)}


def take(name):
    with tempfile.TemporaryDirectory() as folder:
        PARTS[name](Path(folder))
    return name


wanted = sys.argv[1:] or list(PARTS)
examples = [part for name in ("coin_rush", "knockdown", "platformer") for part in ("--example", name)]
for package in (["real_demos", *examples], ["real_engine", "--example", "shaders", "--example", "roads"], ["real_particles", "--example", "particles"], ["real_editor"]):
    subprocess.run(["cargo", "build", "--release", "-q", "-p", *package], cwd=root, check=True)
# Three at a time: more would only wait for the graphics card.
with ThreadPoolExecutor(3) as pool:
    for name in pool.map(take, wanted):
        print("done:", name, flush=True)
