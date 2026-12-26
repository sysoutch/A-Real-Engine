"""Makes the smaller sizes of the website's pictures, for phones and for
places where a picture is shown small.
    python website/tools/small.py
update.mjs offers them to browsers, which pick the one that fits."""
from pathlib import Path

from PIL import Image

site = Path(__file__).resolve().parent.parent
images = site / "img"


def small(path, into, width):
    picture = Image.open(path).convert("RGB")
    if picture.width <= width * 1.1:
        return
    height = round(picture.height * width / picture.width)
    into.parent.mkdir(exist_ok=True)
    picture.resize((width, height), Image.LANCZOS).save(into, quality=80, method=6)


for path in [*images.glob("*.webp"), *images.glob("docs/*.webp")]:
    if path.stem.endswith(("-small", "-middle", "-tiny")):
        continue
    small(path, path.with_name(f"{path.stem}-small.webp"), 1000)

small(images / "landscape.webp", images / "landscape-middle.webp", 1600)
small(images / "landscape-low-poly.webp", images / "landscape-low-poly-middle.webp", 1600)

small(images / "platformer.webp", images / "platformer-middle.webp", 1440)

# Pictures that computers show in a third of the page or less.
for path in [*site.glob("clips/*.webp"), *images.glob("level-*.webp"), images / "roads.webp"]:
    if path.stem.endswith(("-small", "-tiny")):
        continue
    width = 1200 if path.stem == "skies" else 400
    small(path, path.with_name(f"{path.stem}-tiny.webp"), width)

# One picture for each guide on the page that lists them.
THUMBNAILS = {
    "projects": "img/docs/games", "assistant": "img/assistant", "assistant-tools": "clips/docs/camp",
    "visual-scripting": "clips/docs/nodes-by-mouse", "scripting": "img/docs/script", "csharp": "img/docs/new-csharp",
    "javascript": "img/docs/new-javascript", "threejs": "img/docs/sky-garden", "rust": "img/docs/marble", "script-api": "clips/docs/easing",
    "models": "img/docs/models", "objects": "img/docs/things", "library": "img/docs/library-camp", "animation": "clips/docs/movements", "2d": "clips/docs/lamp", "landscape": "img/landscape",
    "terrain": "img/docs/digging", "melting": "img/docs/melt-beam", "walking": "clips/docs/crowd", "cameras": "clips/docs/race", "shaders": "img/docs/own-shaders",
    "worlds": "img/worlds", "interface": "clips/docs/menu", "questions": "img/share",
}
for guide, name in THUMBNAILS.items():
    path = next(site.glob(f"{name}.webp"), None) or site / f"{name}.jpg"
    picture = Image.open(path).convert("RGB")
    # Cut to 16 by 9 around the middle.
    width = min(picture.width, picture.height * 16 // 9)
    height = width * 9 // 16
    left, top = (picture.width - width) // 2, (picture.height - height) // 2
    picture = picture.crop((left, top, left + width, top + height)).resize((640, 360), Image.LANCZOS)
    (images / "docs/guides").mkdir(parents=True, exist_ok=True)
    picture.save(images / f"docs/guides/{guide}.webp", quality=80, method=6)
