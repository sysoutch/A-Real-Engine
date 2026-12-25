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
    subprocess.run([release / program, *map(str, arguments)], cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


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


def makers(to):
    """Only what the Car maker and the Ship maker show of hero()."""
    hero(to, ("vehicles", "ship"))


def hero(to, only=()):
    """The slides behind the text at the top. What matters stands at the right
    of each, and for phones a tall part around it is cut out."""
    size, plain = "2880x1620", ("stylized", "plain", "stylized")
    films = (
        ("examples/shaders", "--shot", to / "landscape", size, "hero"),
        ("examples/meltdown", "--shot", to / "meltdown", size, *plain, "none", 17),
        ("examples/gem_digger", "--shot", to / "gems", size, *plain, "none", 5),
        ("examples/platformer", "--shot", to / "platformer", size, *plain, "Night", 0),
        ("examples/coin_rush", "--cards", to / "rush", size, 9),
        ("examples/car_maker", "--shot", to / "vehicles", size, *plain),
        ("examples/ship_maker", "--shot", to / "ships", size, *plain),
    )
    with ThreadPoolExecutor(3) as pool:
        list(pool.map(lambda film: run(*film), films[5:] if only else films))
    (images / "hero").mkdir(exist_ok=True)

    def cut(slide):
        name, path, middle, top = slide
        picture = Image.open(to / f"{path}.png").convert("RGB")
        width, height = picture.size
        picture = picture.crop((round(width * top), round(height * top), width, height))
        width, height = picture.size
        picture.resize((2560, 1440), Image.LANCZOS).save(images / f"hero/{name}.webp", quality=82, method=6)
        picture.resize((1440, 810), Image.LANCZOS).save(images / f"hero/{name}-middle.webp", quality=80, method=6)
        left = min(width - height * 0.66, max(0, width * middle - height * 0.33))
        tall = picture.crop((round(left), 0, round(left + height * 0.66), height))
        tall.resize((880, 1333), Image.LANCZOS).save(images / f"hero/{name}-tall.webp", quality=78, method=6)

    # Name, picture, where the middle of the tall part is, how much is cut off at the top.
    slides = (
        ("sunset", "landscape/sunset", 0.7, 0),
        ("melt", "meltdown/4-laser", 0.68, 0),
        ("aurora", "landscape/aurora", 0.62, 0),
        ("river", "gems/river", 0.72, 0),
        ("volcano", "rush/level_5", 0.68, 0),
        # Without the row of coins.
        ("ruins", "platformer/ruins", 0.62, 0.12),
        # Only behind the loading bar.
        ("vehicles", "vehicles/01-car", 0.42, 0),
        ("ship", "ships/01-ship", 0.5, 0),
    )
    with ThreadPoolExecutor(6) as pool:
        list(pool.map(cut, [slide for slide in slides if not only or slide[0] in only]))
    # The cards of the small demos: name, picture, where the cut lies, how high it is.
    for name, path, across, part in (("meltdown", "melt", 0.62, 1), ("gem_digger", "river", 0.95, 1), ("car_maker", "vehicles/11-drift", 0.5, 0.8), ("ship_maker", "ship", 0.5, 0.8)):
        if only and name not in ("car_maker", "ship_maker"):
            continue
        # The card of the Car maker shows how it drives.
        picture = to / f"{path}.png" if "/" in path else images / f"hero/{path}.webp"
        picture = Image.open(picture).convert("RGB")
        width, height = picture.size
        high = height * part
        left, top = round((width - high * 1.6) * across), round((height - high) / 2)
        card = picture.crop((left, top, left + round(high * 1.6), top + round(high)))
        card.resize((960, 600), Image.LANCZOS).save(images / f"play-{name}.webp", quality=82, method=6)


PARTS = {part.__name__: part for part in (landscape, coin_rush, levels, demos, platformer, editor, assistant, worlds, hero, makers)}


def take(name):
    with tempfile.TemporaryDirectory() as folder:
        PARTS[name](Path(folder))
    return name


wanted = sys.argv[1:] or [name for name in PARTS if name != "makers"]
examples = [part for name in ("car_maker", "coin_rush", "gem_digger", "knockdown", "meltdown", "platformer", "ship_maker") for part in ("--example", name)]
packages = [] if wanted == ["makers"] else [["real_editor"]]
if not {"editor", "assistant", "worlds"}.issuperset(wanted):
    packages += [["real_demos", *examples]]
    if wanted != ["makers"]:
        packages += [["real_engine", "--example", "shaders", "--example", "roads"], ["real_particles", "--example", "particles"]]
for package in packages:
    subprocess.run(["cargo", "build", "--release", "-q", "-p", *package], cwd=root, check=True)
# Three at a time: more would only wait for the graphics card.
with ThreadPoolExecutor(3) as pool:
    for name in pool.map(take, wanted):
        print("done:", name, flush=True)
