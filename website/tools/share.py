"""Makes img/share.jpg, the picture that shows where a link to the site is
shared, and the icons of the pages. Needs Pillow: python website/tools/share.py"""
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
    import colorsys, math, re
    svg = (site / "img" / "gem.svg").read_text(encoding="utf-8")
    big = size * 4
    image = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    faces = re.findall(r'points="([^"]+)" style="fill:hsl\(calc\(var\(--gem-hue, (\d+)\) - (\d+)\) (\d+)% (\d+)%\)', svg)
    turn = math.radians(-12)
    for points, hue, less, saturation, light in faces:
        corners = []
        for point in points.split():
            x, y = (float(part) for part in point.split(","))
            x, y = x - 32, y - 34
            x, y = x * math.cos(turn) - y * math.sin(turn) + 32, x * math.sin(turn) + y * math.cos(turn) + 34
            corners.append((x * big / 64, y * big / 64))
        color = colorsys.hls_to_rgb((int(hue) - int(less)) / 360, int(light) / 100, int(saturation) / 100)
        color = tuple(round(part * 255) for part in color)
        draw.polygon(corners, fill=color, outline=color)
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
