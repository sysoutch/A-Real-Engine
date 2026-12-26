"""Writes the name of the engine as a picture, for the card that shows while the
editor starts: nothing is there yet that could write letters.
Run it in the repository: python crates/real_editor/tools/wordmark.py"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[3]
TEXT = "A Real Engine"
EDGE = 2

font = ImageFont.truetype(str(ROOT / "website/tools/fonts/Ubuntu-Medium.ttf"), 72)
left, top, right, bottom = font.getbbox(TEXT)
size = (right - left + 2 * EDGE, bottom - top + 2 * EDGE)
picture = Image.new("L", size)
ImageDraw.Draw(picture).text((EDGE - left, EDGE - top), TEXT, font=font, fill=255)
picture.save(ROOT / "crates/real_editor/src/wordmark.png", optimize=True)
