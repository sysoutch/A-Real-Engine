"""Makes the pictures that show where a link is shared, and the icons of the
pages. img/share.jpg is for the first page, and img/share has one for each game
and guide. Needs Pillow: python website/tools/share.py"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

site = Path(__file__).resolve().parent.parent
SIZE = (1200, 630)

def font(size, weight):
    face = ImageFont.truetype(str(site / "tools" / "fonts" / "BricolageGrotesque.ttf"), size)
    # Optical size, weight, width.
    face.set_variation_by_axes([96, weight, 100])
    return face

def text(size, name="Ubuntu-Medium.ttf"):
    return ImageFont.truetype(str(site / "tools" / "fonts" / name), size)

def gem(size):
    """The logo, drawn from img/gem.svg, which update.mjs writes."""
    import colorsys, re
    svg = (site / "img" / "gem.svg").read_text(encoding="utf-8")
    big = size * 4
    image = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    faces = re.findall(r'points="([^"]+)" style="fill:hsl\(calc\(var\(--gem-hue, (\d+)\) - (\d+)\) (\d+)% (\d+)%\)', svg)
    for points, hue, less, saturation, light in faces:
        corners = [tuple(float(part) * big / 64 for part in point.split(",")) for point in points.split()]
        color = colorsys.hls_to_rgb((int(hue) - int(less)) / 360, int(light) / 100, int(saturation) / 100)
        color = tuple(round(part * 255) for part in color)
        draw.polygon(corners, fill=color)
    return image.resize((size, size), Image.LANCZOS)


def icon(size, room=0, back=(0, 0, 0, 0)):
    """The gem without the space around it, or with `room` on every side."""
    big = gem(1024)
    big = big.crop(big.getbbox())
    width = size - 2 * room
    big.thumbnail((width, width), Image.LANCZOS)
    image = Image.new("RGBA", (size, size), back)
    image.alpha_composite(big, ((size - big.width) // 2, (size - big.height) // 2))
    return image


# Browsers and search engines look for favicon.ico first, whatever a page says.
icon(48).save(site / "favicon.ico", append_images=[icon(32), icon(16)], sizes=[(48, 48), (32, 32), (16, 16)])
icon(192).save(site / "img" / "icon-192.png", optimize=True)
# The editor and its installer: the window, the taskbar and Explorer.
icon(256).save(site.parent / "crates/real_editor/src/logo.png", optimize=True)
sizes = (256, 128, 64, 48, 32, 24, 16)
icon(256).save(site.parent / "installer/icon.ico", append_images=[icon(size) for size in sizes[1:]], sizes=[(size, size) for size in sizes])
# iPhones put black behind see-through icons.
icon(180, 26, (232, 240, 244, 255)).convert("RGB").save(site / "img" / "icon-180.png", optimize=True)

picture = Image.open(site / "img" / "landscape.webp").convert("RGB")
# The middle of the landscape, where the crates and the pond are.
scale = SIZE[1] / picture.height * 1.12
picture = picture.resize((round(picture.width * scale), round(picture.height * scale)), Image.LANCZOS)
left = picture.width - SIZE[0]
top = picture.height - SIZE[1]
picture = picture.crop((left, top, left + SIZE[0], top + SIZE[1]))

card = (56, 150, 640, 480)
shadow = Image.new("RGBA", SIZE, (0, 0, 0, 0))
ImageDraw.Draw(shadow).rounded_rectangle([card[0], card[1] + 10, card[2], card[3] + 10], 28, fill=(10, 30, 45, 110))
picture = Image.alpha_composite(picture.convert("RGBA"), shadow.filter(ImageFilter.GaussianBlur(18)))
draw = ImageDraw.Draw(picture)
draw.rounded_rectangle(card, 28, fill=(232, 240, 244, 255))

picture.alpha_composite(gem(72), (card[0] + 36, card[1] + 34))
ink = (20, 32, 42)
draw.text((card[0] + 120, card[1] + 70), "A Real Engine", font=text(34), fill=ink, anchor="lm")
draw.text((card[0] + 40, card[1] + 132), "A game engine", font=font(62, 700), fill=ink)
draw.text((card[0] + 40, card[1] + 200), "for 2D and 3D", font=font(62, 700), fill=ink)
draw.text((card[0] + 40, card[1] + 286), "Editor, Lua and C#, runs in the browser", font=text(25, "Ubuntu-Regular.ttf"), fill=(52, 70, 84))

picture.convert("RGB").save(site / "img" / "share.jpg", quality=88, optimize=True, progressive=True)
print("saved img/share.jpg")

# A game fills its picture, with its name in the corner that says the least.
INK, SOFT, PAPER = (20, 32, 42), (52, 70, 84), (232, 240, 244, 255)
GAMES = {
    # The picture, how far right and down its cut lies, and how large it is.
    "coin_rush": ("Coin rush", "img/coin-rush", (0.0, 0.0), 1.15),
    "glyph_mine": ("Glyph Mine", "img/glyph-mine", (0.0, 0.7), 1.25),
    "platformer": ("Platformer", "img/platformer", (0.1, 1.0), 1.12),
    "landscape": ("Landscape", "img/docs/shore", (0.5, 0.2), 1.0),
    "hybrid": ("Hybrid", "img/hero/looks", (0.5, 0.45), 1.0),
    "meltdown": ("Meltdown", "img/hero/melt", (0.8, 0.5), 1.05),
    "gem_digger": ("Gem digger", "img/hero/river", (0.9, 0.4), 1.05),
    "car_maker": ("Car maker", "img/hero/vehicles", (0.0, 0.3), 1.05),
    "ship_maker": ("Ship maker", "img/hero/ship", (0.0, 0.3), 1.2),
}
# A guide has its name on the left and a cut from one of its pictures on the
# right: the left, upper and right edge of the cut, in parts of the picture.
GUIDES = {
    "docs": ("Guides for the game engine", "img/editor", (0.27, 0.13, 0.62)),
    "projects": ("Projects and presets", "img/docs/games", (0.337, 0.0, 0.667)),
    "assistant": ("Working with an assistant", "img/assistant", (0.35, 0.13, 0.67)),
    "assistant-tools": ("The tools of the assistant", "clips/docs/camp", (0.38, 0.13, 0.7)),
    "visual-scripting": ("Scripts without code", "img/docs/nodes", (0.14, 0.1, 0.72)),
    "scripting": ("Writing scripts", "img/docs/script", (0.42, 0.13, 0.98)),
    "javascript": ("Scripts in JavaScript", "img/docs/new-javascript", (0.06, 0.0, 0.72)),
    "threejs": ("Games written for three.js", "img/docs/sky-garden", (0.2, 0.0, 0.82)),
    "csharp": ("Scripts in C#", "img/docs/new-csharp", (0.06, 0.0, 0.72)),
    "rust": ("Games in Rust", "img/docs/marble", (0.18, 0.0, 0.8)),
    "script-api": ("All script functions", "clips/docs/easing", (0.12, 0.0, 0.745)),
    "models": ("3D models", "img/docs/models", (0.37, 0.155, 0.68)),
    "library": ("The library", "img/docs/library-camp", (0.12, 0.0, 0.78)),
    "objects": ("Things and figures", "img/docs/things", (0.1, 0.0, 0.8)),
    "2d": ("2D games", "clips/docs/lamp", (0.32, 0.0, 0.93)),
    "animation": ("Animation", "clips/docs/movements", (0.205, 0.02, 0.81)),
    "landscape": ("Landscapes", "clips/skies", (0.1, 0.0, 0.516)),
    "terrain": ("Ground to dig in", "img/docs/terrain", (0.02, 0.0, 0.62)),
    "melting": ("Rock that melts", "img/docs/melt-beam", (0.1, 0.0, 0.7)),
    "cameras": ("Cameras for screens and maps", "clips/docs/race", (0.1, 0.0, 0.8)),
    "walking": ("Figures that find their way", "clips/docs/crowd", (0.15, 0.05, 0.8)),
    "shaders": ("Shaders", "img/docs/own-shaders", (0.1, 0.05, 0.7)),
    "worlds": ("Worlds from text", "img/worlds", (0.22, 0.13, 0.56)),
    "interface": ("User interfaces", "clips/docs/menu", (0.19, 0.0, 0.81)),
    "questions": ("Common questions", "img/landscape-low-poly", (0.4, 0.0, 0.95)),
}
(site / "img" / "share").mkdir(exist_ok=True)


def save(picture, name):
    picture.convert("RGB").save(site / "img" / "share" / f"{name}.jpg", quality=86, optimize=True, progressive=True)


# The page of the library looks like a game's, with a line of its own.
PAGES = {"library": ("Free things for games", "img/docs/library-camp", (0.5, 0.35), 1.0)}

for name, (title, path, (right, down), zoom) in {**GAMES, **PAGES}.items():
    picture = Image.open(site / f"{path}.webp").convert("RGB")
    scale = max(SIZE[0] / picture.width, SIZE[1] / picture.height) * zoom
    picture = picture.resize((round(picture.width * scale), round(picture.height * scale)), Image.LANCZOS)
    left, top = round((picture.width - SIZE[0]) * right), round((picture.height - SIZE[1]) * down)
    picture = picture.crop((left, top, left + SIZE[0], top + SIZE[1])).convert("RGBA")
    face = font(76, 700)
    wide = max(ImageDraw.Draw(picture).textlength(title, font=face), 390)
    card = (40, SIZE[1] - 222, round(40 + 72 + wide), SIZE[1] - 40)
    shadow = Image.new("RGBA", SIZE, (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle([card[0], card[1] + 10, card[2], card[3] + 10], 24, fill=(10, 30, 45, 120))
    picture = Image.alpha_composite(picture, shadow.filter(ImageFilter.GaussianBlur(18)))
    draw = ImageDraw.Draw(picture)
    draw.rounded_rectangle(card, 24, fill=PAPER)
    draw.text((card[0] + 34, card[1] + 62), title, font=face, fill=INK, anchor="lm")
    picture.alpha_composite(gem(44), (card[0] + 32, card[1] + 114))
    draw.text((card[0] + 86, card[1] + 137), "Play it in your browser" if name in GAMES else "The library", font=text(29), fill=SOFT, anchor="lm")
    save(picture, name)

for name, (title, path, (left, top, right)) in GUIDES.items():
    picture = Image.open(site / f"{path}.webp").convert("RGB")
    room = (680, SIZE[1])
    # As wide as asked for, or as the picture is high enough for.
    top *= picture.height
    wide = min((right - left) * picture.width, (picture.height - top) * room[0] / room[1])
    left = (left + right) / 2 * picture.width - wide / 2
    cut = (left, top, left + wide, top + wide * room[1] / room[0])
    image = Image.new("RGBA", SIZE, PAPER)
    image.paste(picture.resize(room, Image.LANCZOS, box=cut), (SIZE[0] - room[0], 0))
    draw = ImageDraw.Draw(image)
    image.alpha_composite(gem(64), (44, 48))
    draw.text((122, 82), "A Real Engine", font=text(32), fill=INK, anchor="lm")
    # As many words in a line as fit.
    face, lines = font(66, 700), [""]
    for word in title.split():
        longer = f"{lines[-1]} {word}".strip()
        if draw.textlength(longer, font=face) <= 430:
            lines[-1] = longer
        else:
            lines.append(word)
    for index, line in enumerate(line for line in lines if line):
        draw.text((48, 212 + index * 72), line, font=face, fill=INK)
    draw.text((48, SIZE[1] - 62), "arealengine.com/docs" if name == "docs" else "Guide", font=text(28), fill=SOFT, anchor="lm")
    save(image, name if name == "docs" else f"docs-{name}")
print(f"saved {len(GAMES) + len(GUIDES)} pictures in img/share")
