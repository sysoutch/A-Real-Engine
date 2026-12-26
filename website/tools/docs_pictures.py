"""Takes the pictures and clips of the guides anew and writes them into
website/img/docs and website/clips/docs.
    python website/tools/docs_pictures.py [guide ...]
Needs ffmpeg and Pillow. What is in them is set up in
crates/real_editor/src/pictures/docs.rs. Afterwards, run
node website/tools/update.mjs."""
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).resolve().parent.parent.parent
images = root / "website/img/docs"
clips = root / "website/clips/docs"
previews = root / "crates/real_editor/previews"
font = root / "website/tools/fonts/Ubuntu-Medium.ttf"

# Picture: (where it is taken, the part of it to show or None for all). Several
# parts stand next to each other, for long lists.
PICTURES = {
    "projects": {
        "hub": ("hub", None),
        "phone": ("phone", None),
        "export": ("export", (548, 270, 1372, 890)),
    },
    "library": {},
    "assistant": {"menu": ("menu", (0, 0, 1200, 720))},
    "scripting": {
        "script": ("script", None),
        "new-csharp": ("new-csharp", (560, 380, 1360, 860)),
        "new-javascript": ("new-javascript", (560, 380, 1360, 860)),
        "mistake": ("mistake", (330, 620, 1440, 1152)),
        "mistake-csharp": ("mistake-csharp", (330, 620, 1440, 1152)),
    },
    "visual-scripting": {
        "nodes": ("first", None),
        "nodes-list": ("list", (344, 100, 1690, 936)),
        "nodes-text": ("text", (344, 100, 1690, 936)),
        "nodes-markdown": ("markdown", (344, 100, 1690, 936)),
    },
    "rust": {"rust-editor": ("rust-editor", None)},
    "models": {"models": ("models", None), "new-model": ("new-model", None), "clean-up": ("clean-up", None), "replace": ("replace", (0, 0, 1440, 900))},
    "objects": {"things": ("things", None), "things-editor": ("things-editor", None), "toppings": ("toppings", None), "figures": ("figures", None)},
    "shaders": {"shaders": ("shaders", None)},
    "2d": {"lights-2d": ("lights", None)},
    # Objects that become sprites, a part of the guide about 2D.
    "sprites": {
        "sprite-menu": ("menu", None), "sprite-recipe": ("recipe", None),
        "sprite-sides": ("sides", None), "sprite-palettes": ("palettes", None),
    },
    # Levels of tiles, a part of the guide about 2D.
    "tiles": {"tileset": ("tileset", None)},
    "animation": {"states": ("states", [(1443, 885, 1917, 1692), (1443, 1692, 1917, 2431)]), "sheet": ("sheet", None)},
    "landscape": {"environment": ("environment", [(1443, 285, 1917, 1230), (1443, 1230, 1917, 2338)])},
    "cameras": {"camera-picture": ("cameras", None)},
    "walking": {"walkable": ("walkable", None)},
    "interface": {"editor": ("editor", None), "create": ("create", (0, 0, 1000, 800))},
}
# Clip: (its folder, size, strength of compression, moment of its picture, and
# the part of it to show if not all: width, height, left, top)
CLIPS = {
    "projects": {"kart": ("kart", (960, 540), 28, 0.63), "flying": ("flying", (960, 540), 28, 0.465)},
    "assistant": {"camp": ("camp", (1440, 864), 25, 0.99)},
    "scripting": {"easing": ("easing", (960, 540), 25, 0.17)},
    "visual-scripting": {
        "nodes-by-mouse": ("by-mouse", (1280, 720), 24, 0.99, (1344, 756, 344, 100)),
        "nodes-live": ("live", (1280, 720), 24, 0.25, (1344, 756, 344, 100)),
    },
    "2d": {"lamp": ("lamp", (960, 540), 25, 0.2), "lamp-circle": ("lamp-circle", (960, 540), 25, 0.75)},
    "tiles": {"painting": ("painting", (1440, 864), 26, 0.62)},
    "animation": {
        "movements": ("movements", (960, 540), 23, 0.3, (960, 540, 150, 150)),
        "rules": ("rules", (960, 540), 28, 0.5),
        "sprite": ("sprite", (1440, 864), 25, 0.0),
    },
    "cameras": {"race": ("race", (960, 540), 27, 0.6)},
    "walking": {"crowd": ("crowd", (960, 540), 28, 0.3)},
    "interface": {"menu": ("menu", (960, 540), 26, 0.48)},
}
# This frame of the clip with the kart shows a drift.
DRIFT = 341
GAMES = [
    ("Jump and run", "3d-jump-and-run-third-person-free"), ("Shooter", "3d-shooter-first-person"),
    ("Kart", "3d-kart-third-person-free"), ("Flying", "3d-flying-third-person-free"), ("Blocks", "3d-blocks-third-person-free"),
    ("Adventure", "3d-adventure-third-person-free"), ("Puzzle", "3d-puzzle-top-down"),
    ("Flying in 2D", "2d-flying-sidescroller"),
]
GAMES_2D = [
    ("Jump and run", "2d-jump-and-run-sidescroller"), ("Shooter from the side", "2d-shooter-sidescroller"),
    ("Shooter from above", "2d-shooter-top-down"), ("Kart", "2d-kart-top-down"), ("Flying", "2d-flying-sidescroller"),
    ("Blocks", "2d-blocks-sidescroller"), ("Adventure", "2d-adventure-top-down"), ("Puzzle", "2d-puzzle-top-down"),
]
CAMERAS = [
    ("First person", "3d-jump-and-run-first-person"), ("Third person, free", "3d-jump-and-run-third-person-free"),
    ("Third person, sidescroller", "3d-jump-and-run-third-person-sidescroller"),
    ("Third person, isometric", "3d-jump-and-run-third-person-isometric"),
    ("Third person, top down", "3d-adventure-third-person-top-down"), ("On the driver's seat", "3d-kart-first-person"),
]
PLANES = [
    ("Trainer", "trainer"), ("Stunt plane", "stunt"),
    ("Biplane, low poly", "biplane_low_poly"), ("Jet, low poly", "jet_low_poly"),
]
THEMES = [
    ("Midnight", "settings"), ("Daylight", "states"), ("Candy", "settings"),
    ("Parchment", "buttons"), ("Terminal", "show"), ("Contrast", "states"),
]
LOOKS = ["Plain", "Natural", "Vivid", "Warm", "Cold", "Cinematic", "Dreamy", "Noir", "Retro"]
SKIES = ["Clear", "Fair", "Overcast", "Storm", "Golden hour", "Sunset", "Night", "Aurora", "Candy"]


def save(picture, name):
    picture.convert("RGB").save(images / f"{name}.webp", quality=84, method=6)


def side_by_side(picture, parts, gap=16):
    parts = [picture.convert("RGB").crop(part) for part in parts]
    high = max(part.height for part in parts) + 2 * gap
    whole = Image.new("RGB", (sum(part.width + gap for part in parts) + gap, high), "#1e2026")
    x = gap
    for part in parts:
        whole.paste(part, (x, gap))
        x += part.width + gap
    return whole


def grid(name, columns, parts, size=(640, 360), gap=8):
    """Pictures side by side, each with its name on it."""
    rows = -(-len(parts) // columns)
    whole = Image.new("RGB", (columns * (size[0] + gap) - gap, rows * (size[1] + gap) - gap), "white")
    draw = ImageDraw.Draw(whole, "RGBA")
    face = ImageFont.truetype(str(font), 24)
    for index, (label, path) in enumerate(parts):
        x, y = index % columns * (size[0] + gap), index // columns * (size[1] + gap)
        whole.paste(Image.open(path).convert("RGB").resize(size, Image.LANCZOS), (x, y))
        wide = draw.textlength(label, font=face)
        draw.rounded_rectangle((x + 12, y + size[1] - 52, x + 36 + wide, y + size[1] - 12), 8, fill=(20, 28, 38, 215))
        draw.text((x + 24, y + size[1] - 47), label, font=face, fill="white")
    save(whole, name)


def film(guide, name, taken):
    folder, (width, height), strength, moment, *part = CLIPS[guide][name]
    cut = "crop={}:{}:{}:{},".format(*part[0]) if part else ""
    frames = sorted((taken / folder).iterdir())
    subprocess.run([
        "ffmpeg", "-y", "-v", "error", "-framerate", "30", "-i", str(taken / folder / f"%04d{frames[0].suffix}"),
        "-vf", f"{cut}scale={width}:{height}:flags=lanczos", "-c:v", "libx264", "-profile:v", "high",
        "-pix_fmt", "yuv420p", "-crf", str(strength), "-preset", "slow", "-movflags", "+faststart",
        str(clips / f"{name}.mp4"),
    ], check=True)
    picture = Image.open(frames[int(moment * (len(frames) - 1))]).convert("RGB")
    if part:
        wide, high, left, top = part[0]
        picture = picture.crop((left, top, left + wide, top + high))
    picture.resize((width, height), Image.LANCZOS).save(clips / f"{name}.webp", quality=84, method=6)


def library(taken):
    save(Image.open(taken / "editor.png"), "library")
    # Only the game, without the editor around it.
    for file, name in (("stylized", "library-camp"), ("low-poly", "library-camp-low-poly")):
        game = Image.open(taken / f"{file}.png").crop((252, 160, 2188, 1150))
        save(game.crop((90, 0, 1850, 990)).resize((1600, 900), Image.LANCZOS), name)


def take(guide):
    # The guide about Rust shows an editor that was built with a game.
    editor = "examples/editor" if guide == "rust" else "real_editor"
    with tempfile.TemporaryDirectory() as folder:
        if guide == "library":
            # Needs a copy of the repository A-Real-Engine-Assets next to this one.
            shop = next(up / "a-real-engine-assets" for up in root.parents if (up / "a-real-engine-assets").is_dir())
            run = [root / "target/release/real_editor", "--shot", folder, f"library-camp {shop}"]
            subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            library(Path(folder))
            return
        run = [root / "target/release" / editor, "--shot", folder, f"docs {guide}"]
        subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        taken = Path(folder) / guide
        for name, (file, part) in PICTURES[guide].items():
            picture = Image.open(taken / f"{file}.png")
            if name == "sheet":
                # On a dark ground, as the editor shows it.
                ground = Image.new("RGBA", picture.size, "#22252c")
                picture = Image.alpha_composite(ground, picture)
            if isinstance(part, list):
                picture = side_by_side(picture, part)
            elif part:
                picture = picture.crop(part)
            save(picture, name)
        if guide == "walking":
            subprocess.run(["cargo", "build", "--release", "-q", "-p", "real_demos", "--example", "walkers"], cwd=root, check=True)
            run = [root / "target/release/examples/walkers", "--shot", taken / "crowd", "960x540", "stylized", "film"]
            subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for name in CLIPS.get(guide, {}):
            film(guide, name, taken)
        if guide == "rust":
            run = [root / "target/release/examples/guide_pictures", "--shot", folder, "1600x900"]
            subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            for name in ("marble", "lighthouse"):
                save(Image.open(Path(folder) / f"{name}.png"), name)
        if guide == "projects":
            # A drift, for the guide about driving.
            save(Image.open(sorted((taken / "kart").iterdir())[DRIFT]), "driving")
            grid("games", 4, [(label, previews / f"{file}.jpg") for label, file in GAMES])
            grid("games-2d", 4, [(label, previews / f"{file}.jpg") for label, file in GAMES_2D])
            grid("cameras", 3, [(label, previews / f"{file}.jpg") for label, file in CAMERAS])
        if guide == "interface":
            run = [root / "target/release/examples/interface_parts", "--tour", folder, "1280x720"]
            subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            grid("themes", 2, [(name, Path(folder) / ("settings-0.png" if name == "Midnight" else f"{name}-{page}.png".lower())) for name, page in THEMES], (800, 450))
            subprocess.run([root / "target/release/real_editor", "--shot", folder, "parts"], cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            save(Image.open(Path(folder) / "all-1600.png"), "parts")
        if guide == "2d":
            save(Image.open(taken / "maps.png"), "maps-2d")
            grid("looks-2d", 2, [(label, taken / f"{file}.png") for label, file in [("Stylized", "stylized"), ("Pixel art", "pixels")]], (960, 540))
        if guide == "models":
            grid("quality", 2, [(name.title(), taken / f"quality-{name}.png") for name in ["low", "medium", "high", "ultra"]], (800, 450))
            small = root / "website/img"
            grid("styles", 2, [("Stylized", small / "coin-rush.webp"), ("Low poly", small / "coin-rush-low-poly.webp")], (800, 500))
        if guide == "landscape":
            grid("looks", 3, [(name, taken / f"look-{name}.png") for name in LOOKS])
            grid("skies", 3, [(name, taken / f"sky-{name}.png") for name in SKIES])
            grid("shade", 2, [("Without shadows and corner shade", taken / "shade-without.png"), ("With both", taken / "shade-with.png")], (800, 450))
    return guide


def demos():
    """Pictures from demos, and the editor's brushes for ground."""
    # Example: {name of its picture: name on the website}
    wanted = {
        "gem_digger": {"river": "terrain", "digging": "digging"},
        "sky_garden": {"1-islands": "sky-garden"},
        "custom_shaders": {"shaders-drink": "own-shaders"},
    }
    names = [part for example in wanted for part in ("--example", example)]
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "real_demos", *names], cwd=root, check=True)
    with tempfile.TemporaryDirectory() as folder:
        for example, pictures in wanted.items():
            run = [root / "target/release/examples" / example, "--shot", folder, "1600x900"]
            subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            for taken, name in pictures.items():
                save(Image.open(Path(folder) / f"{taken}.png"), name)
        subprocess.run([root / "target/release/real_editor", "--shot", folder, "paths"], cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        save(Image.open(Path(folder) / "2-points.png"), "path-points")
        subprocess.run([root / "target/release/real_editor", "--shot", folder, "ground large"], cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        shaped = sorted(Path(folder).glob("*-4-dig.png"), key=lambda path: int(path.name.split("-")[0]))
        save(Image.open(shaped[0]), "shape-ground")
    return "demos"


def views():
    """Places in the engine's examples that show one thing each."""
    # Example: {name of its view: name of the picture}
    wanted = {
        "shaders": {"stones": "stones", "shore": "shore", "snowy_path": "snow"},
        "roads": {"slopes": "ground", "wall": "wall"},
    }
    names = [part for example in wanted for part in ("--example", example)]
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "real_engine", *names], cwd=root, check=True)
    for example, pictures in wanted.items():
        for view, name in pictures.items():
            with tempfile.TemporaryDirectory() as folder:
                run = [root / "target/release/examples" / example, "--shot", folder, "1600x900", view]
                subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                save(Image.open(Path(folder) / f"{view}.png"), name)
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "real_paths", "--example", "paths"], cwd=root, check=True)
    with tempfile.TemporaryDirectory() as folder:
        run = [root / "target/release/examples/paths", "--shot", folder, "1600x900"]
        subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        grid("paths", 2, [("Stylized", Path(folder) / "all.png"), ("Low poly", Path(folder) / "all_low_poly.png")], (960, 540))
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "real_vehicles", "--example", "vehicles"], cwd=root, check=True)
    with tempfile.TemporaryDirectory() as folder:
        run = [root / "target/release/examples/vehicles", "--shot", folder, ",".join(["all", *(view.split("_")[0] for _, view in PLANES)])]
        subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        # For the front page.
        save(Image.open(Path(folder) / "all.png").convert("RGB").crop((150, 60, 1430, 860)), "garage")
        grid("vehicles", 2, [("Stylized", Path(folder) / "all.png"), ("Low poly", Path(folder) / "all_low_poly.png")], (960, 540))
        grid("airplanes", 2, [(label, Path(folder) / f"{view}.png") for label, view in PLANES], (960, 540))
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "real_demos", "--example", "plants"], cwd=root, check=True)
    with tempfile.TemporaryDirectory() as folder:
        run = [root / "target/release/examples/plants", "--shot", folder, "1600x900"]
        subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        save(Image.open(Path(folder) / "garden.png"), "plants")
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "real_runtime", "--example", "footsteps"], cwd=root, check=True)
    with tempfile.TemporaryDirectory() as folder:
        run = [root / "target/release/examples/footsteps", "--shot", folder]
        subprocess.run(run, cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        save(Image.open(Path(folder) / "walking.png"), "footsteps")
    return "views"


images.mkdir(parents=True, exist_ok=True)
clips.mkdir(parents=True, exist_ok=True)
if not shutil.which("ffmpeg"):
    sys.exit("ffmpeg is missing")
wanted = sys.argv[1:] or [*PICTURES, "views", "demos"]
subprocess.run(["cargo", "build", "--release", "-q", "-p", "real_editor"], cwd=root, check=True)
if "rust" in wanted:
    games = ["-p", "lighthouse", "--example", "editor", "-p", "real_demos", "--example", "guide_pictures"]
    subprocess.run(["cargo", "build", "--release", "-q", *games], cwd=root, check=True)
# One game at a time, so that the computer stays usable.
apart = {"views": views, "demos": demos}
for name in wanted:
    print("done:", apart[name]() if name in apart else take(name), flush=True)
