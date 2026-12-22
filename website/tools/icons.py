"""Draws icons of Phosphor as SVG files into website/icons, from the font the
engine brings (crates/real_ui/icons/Phosphor.ttf). Needs fontTools:
    python website/tools/icons.py arrow-left arrow-right
Add `fill` after a name's dash for the filled kind: play-fill."""
import re
import sys
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

root = Path(__file__).resolve().parent.parent.parent
names = dict(re.findall(r'\("([a-z0-9-]+)", \'\\u\{([0-9A-Fa-f]+)\}\'\)', (root / "crates/real_ui/src/icon_names.rs").read_text(encoding="utf-8")))

for wanted in sys.argv[1:]:
    filled = wanted.endswith("-fill")
    name = wanted.removesuffix("-fill")
    if name not in names:
        sys.exit(f"there is no icon named {name}")
    font = TTFont(root / "crates/real_ui/icons" / ("Phosphor-Fill.ttf" if filled else "Phosphor.ttf"))
    glyph = font.getBestCmap()[int(names[name], 16)]
    size = font["head"].unitsPerEm
    scale = 256 / size
    pen = SVGPathPen(font.getGlyphSet(), lambda number: f"{number:.2f}")
    # Fonts count upwards from the base line, pictures downwards from the top.
    font.getGlyphSet()[glyph].draw(TransformPen(pen, (scale, 0, 0, -scale, 0, font["hhea"].ascent * scale)))
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="currentColor"><path d="{pen.getCommands()}"/></svg>\n'
    (root / "website/icons" / f"{wanted}.svg").write_text(svg, encoding="utf-8", newline="\n")
    print("drew", wanted)
