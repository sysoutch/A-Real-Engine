"""Copies the browser builds from dist/web into website/play, without the
Windows user name in them, and writes their sizes and versions into play.js and
the front page. Git leaves out the large files, game_bg.wasm: publish_games.py puts
them into the repository A-Real-Engine-Games, where the website gets them.
    python website/tools/games.py [name of a game ...]
Build them first: web\\build.ps1 platformer, coin_rush, glyph_mine -Package real_demos
and web\\build.ps1 shaders (the landscape)."""
import gzip
import hashlib
import os
import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent.parent
user = os.environ.get("USERNAME", "").encode()
script = root / "website/play/play.js"
text = script.read_text(encoding="utf-8")
front = root / "website/index.html"
page = front.read_text(encoding="utf-8")
games = [("coin_rush", "coin_rush"), ("platformer", "platformer"), ("glyph_mine", "glyph_mine"), ("shaders", "landscape"),
         ("hybrid", "hybrid"), ("meltdown", "meltdown"), ("gem_digger", "gem_digger"), ("car_maker", "car_maker"), ("ship_maker", "ship_maker")]
for built, name in games:
    if sys.argv[1:] and name not in sys.argv[1:]:
        continue
    for file in ["game_bg.wasm", "game.js"]:
        data = (root / "dist/web" / built / file).read_bytes()
        # The same length, so that nothing in the program moves.
        if user:
            # Only at the start of a word, as in every path: other words may hold it too.
            name_in = re.compile(rb"(?<![a-z])" + re.escape(user), re.IGNORECASE)
            data = name_in.sub(b"x" * len(user), data)
            assert not name_in.search(data), f"{file} of {name} still holds the user name"
        (root / "website/play" / name).mkdir(exist_ok=True)
        (root / "website/play" / name / file).write_bytes(data)
        if file.endswith(".wasm"):
            text, found = re.subn(rf"(\n  {name}: \{{.*?\bsize: )\d+", rf"\g<1>{len(data)}", text)
            assert found == 1, f"play.js has no size for {name}"
            version = hashlib.sha256(data).hexdigest()[:16]
            text, found = re.subn(rf'(\n  {name}: \{{.*?\bwasm: ")[^"]*', rf"\g<1>{version}", text)
            assert found == 1, f"play.js has no version for {name}"
            # The first one belongs to the pictures at the top, which say no size.
            # Servers send it compressed: that is what a visitor loads.
            page, found = re.subn(rf'((?:<section (?!class="opening)[^>]*data-game="{name}"|data-size="{name}").*?Loads )\d+', rf"\g<1>{round(len(gzip.compress(data, 6)) / 1e6)}", page, count=1, flags=re.S)
            assert found == 1, f"the front page has no size for {name}"
            print(f"{name}: {len(data) / 1e6:.1f} MB")
script.write_text(text, encoding="utf-8", newline="\n")
front.write_text(page, encoding="utf-8", newline="\n")
