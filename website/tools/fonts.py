"""Makes the small fonts of the website out of the full ones in tools/fonts:
only the letters of European languages and the signs the pages use.
    python website/tools/fonts.py
Needs fontTools and brotli. Run it again when a page shows a sign that is not
in a font. The licenses want changed fonts to say so in their names."""
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

sys.stdout.reconfigure(encoding="utf-8")
site = Path(__file__).resolve().parent.parent
used = {ord(letter) for page in site.rglob("*.html") for letter in page.read_text(encoding="utf-8")}
letters = used | {*range(0x20, 0x180), *range(0x2010, 0x2028), 0x20AC, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212}

for name in ["Ubuntu-Regular", "Ubuntu-Medium", "BricolageGrotesque", "Hack-Regular"]:
    font = TTFont(site / "tools/fonts" / f"{name}.ttf")
    if "fvar" in font:
        # Headings have one width and one weight.
        font = instancer.instantiateVariableFont(font, {"wdth": 100, "wght": 600})
    options = subset.Options()
    options.flavor = "woff2"
    options.layout_features = ["kern", "liga", "calt", "ccmp", "mark", "mkmk", "locl"]
    # Hints are for old screens and take most of the room.
    options.hinting = False
    options.name_IDs = ["*"]
    cutter = subset.Subsetter(options)
    cutter.populate(unicodes=letters)
    cutter.subset(font)
    for record in font["name"].names:
        if record.nameID in (1, 4, 16):
            record.string = f"{record.toUnicode()} derivative A Real Engine Web"
    font.flavor = "woff2"
    into = site / "fonts" / f"{name}-web.woff2"
    font.save(into)
    missing = sorted(chr(code) for code in used - set(font.getBestCmap()) if code > 32)
    print(f"{into.name}: {into.stat().st_size / 1000:.0f} KB", "without", "".join(missing) if missing else "nothing")
